//! 수강 변동 안내 시험 (v0.1.16).
//!
//! 1. 실제로 일어난 추가·취소만, 한 번씩만 적힌다. 되돌아간 작업은 흔적이 없다.
//! 2. 최초 명단 · 작업공간 복사 · 금액 수정은 안내 대상이 아니다.
//! 3. 안내 기록은 회계자료를 건드리지 않는다.

use rusqlite::params;

use crate::db::backup::BackupKind;
use crate::db::Db;
use crate::error::AppResult;
use crate::excel::{self, Staged};
use crate::model::{
    AdjustmentInput, CostItem, DepartmentInput, EnrollmentInput, Fee, WorkspaceCopyInput,
    WorkspaceInput,
};
use crate::repo;
use crate::repo::enrollment::EnrollmentRow;
use crate::repo::notice::{self, NoticeRow};

struct F {
    db: Db,
    year: i64,
    ws: i64,
    items: Vec<CostItem>,
}

fn adj(on: &str) -> Option<AdjustmentInput> {
    Some(AdjustmentInput {
        occurred_on: Some(on.into()),
        note: None,
    })
}

impl F {
    /// 기능을 켜 둔 학교
    fn new() -> Self {
        let f = Self::with(Db::open_memory().unwrap());
        f.feature(true);
        f
    }

    fn with(db: Db) -> Self {
        let year = db.write(|c| repo::year::create_year(c, 2026, "2026학년도")).unwrap();
        let items = db.read(|c| repo::cost_items(c)).unwrap();
        let mut f = Self { db, year, ws: 0, items };
        f.ws = f.workspace("9월", "2026-09-01", "2026-09-30");
        f
    }

    fn workspace(&self, name: &str, from: &str, to: &str) -> i64 {
        let input = WorkspaceInput {
            name: name.into(),
            start_date: from.into(),
            end_date: to.into(),
            note: None,
        };
        self.db.write(|c| repo::year::create_workspace(c, self.year, &input)).unwrap()
    }

    fn student(&self, no: i64, name: &str) -> i64 {
        self.db
            .write(|c| {
                c.execute(
                    "INSERT INTO student (year_id, grade, class_no, student_no, name, phone, phone2)
                     VALUES (?1, 3, '2', ?2, ?3, ?4, '')",
                    params![self.year, no, name, format!("010-0000-{no:04}")],
                )?;
                Ok(c.last_insert_rowid())
            })
            .unwrap()
    }

    fn dept(&self, name: &str, class_name: &str) -> i64 {
        let input = DepartmentInput {
            name: name.into(),
            class_name: Some(class_name.into()),
            teacher: Some("김강사".into()),
            days: None,
            note: None,
            fees: vec![Fee { item_code: "INSTRUCTOR".into(), amount: 50_000 }],
            capacity: None,
            allowed_grades: Vec::new(),
            custom_sessions: 0,
        };
        self.db.write(|c| repo::department::create(c, self.ws, &input)).unwrap()
    }

    /// 명령 `enrollment_create` 와 같은 차례로 한 트랜잭션에서 한다.
    fn add(&self, s: i64, d: i64, a: Option<AdjustmentInput>, notice: bool) -> AppResult<i64> {
        self.db.write(|c| {
            let input = EnrollmentInput {
                student_id: s,
                department_id: d,
                fees: Vec::new(),
                reason: None,
            };
            let id = repo::enrollment::create(c, self.ws, &input, &self.items)?;
            if let Some(a) = a.as_ref() {
                repo::adjustment::create_additional(c, id, a, &self.items)?;
            }
            if notice {
                notice::record(c, id, notice::ADD)?;
            }
            Ok(id)
        })
    }

    /// 명령 `enrollment_cancel` 과 같은 차례.
    fn cancel(&self, e: i64, amount: Option<i64>, a: Option<AdjustmentInput>) -> AppResult<()> {
        let fees = amount.map(|n| vec![Fee { item_code: "INSTRUCTOR".into(), amount: n }]);
        self.db.write(|c| {
            let before = repo::enrollment::get(c, e, &self.items)?;
            repo::enrollment::cancel(c, e, fees.as_deref(), "개인 사정", &self.items)?;
            if let Some(a) = a.as_ref() {
                repo::adjustment::create_refund(c, e, &before, a, &self.items)?;
            }
            Ok(())
        })
    }

    fn restore(&self, e: i64) {
        self.db
            .write(|c| repo::enrollment::restore(c, e, false, "착오", &self.items))
            .unwrap()
    }

    fn upload(&self, rows: &[(i64, i64)], notice: bool) {
        let staged = Staged::Enrollments(
            rows.iter()
                .map(|&(student_id, department_id)| EnrollmentRow { student_id, department_id })
                .collect(),
        );
        self.db
            .write(|c| {
                if notice {
                    excel::commit_with_notice(c, staged, self.year, Some(self.ws))
                } else {
                    excel::commit(c, staged, self.year, Some(self.ws))
                }
            })
            .unwrap();
    }

    /// 생긴 차례대로.
    fn rows(&self) -> Vec<NoticeRow> {
        let mut v = self.db.read(|c| notice::list(c, self.ws)).unwrap().rows;
        v.sort_by_key(|r| r.id);
        v
    }

    fn kinds(&self) -> Vec<String> {
        self.rows().into_iter().map(|r| r.kind).collect()
    }

    fn set(&self, ids: &[i64], status: &str) -> usize {
        self.db.write(|c| notice::set_status(c, ids, status)).unwrap()
    }

    fn feature(&self, on: bool) {
        self.db
            .write(|c| repo::setting::set(c, "feature.enroll_notice", if on { "1" } else { "0" }))
            .unwrap();
    }

    fn version(&self) -> i64 {
        self.db
            .read(|c| {
                Ok(c.query_row(
                    "SELECT data_version FROM workspace WHERE id = ?1",
                    params![self.ws],
                    |r| r.get(0),
                )?)
            })
            .unwrap()
    }
}

#[test]
fn 금액_변동과_관계없이_추가와_취소를_적는다() {
    let f = F::new();
    let d = f.dept("로봇과학", "A반");
    let s: Vec<i64> = (1..=4).map(|i| f.student(i, &format!("김가명{i}"))).collect();

    f.add(s[0], d, None, true).unwrap();
    f.add(s[1], d, adj("2026-09-10"), true).unwrap();
    let 무변동 = f.add(s[2], d, None, false).unwrap();
    let 환불 = f.add(s[3], d, None, false).unwrap();
    f.cancel(무변동, None, None).unwrap();
    f.cancel(환불, Some(0), adj("2026-09-10")).unwrap();

    let rows = f.rows();
    assert_eq!(f.kinds(), ["ADD", "ADD", "CANCEL", "CANCEL"]);
    assert!(rows.iter().all(|r| r.status == "PENDING" && r.done_at.is_none() && !r.changed));

    // 학생·부서·연락처가 그 기록의 것이다
    let 재료 = f.db.read(|c| notice::compose(c, &[rows[1].id])).unwrap();
    assert_eq!(재료.len(), 1);
    assert_eq!((재료[0].name.as_str(), 재료[0].phone.as_str()), ("김가명2", "010-0000-0002"));
    assert_eq!((재료[0].dept_name.as_str(), 재료[0].teacher.as_str()), ("로봇과학", "김강사"));
    assert_eq!(f.db.read(|c| notice::latest_of(c, 환불)).unwrap(), Some(rows[3].id));
}

#[test]
fn 되돌아간_작업은_기록을_남기지_않는다() {
    let f = F::new();
    let d = f.dept("로봇과학", "A반");
    let s = f.student(1, "김가명");

    // 추가징수 등록 실패 → 수강도 안내도 없다
    assert!(f.add(s, d, adj("날짜아님"), true).is_err());
    assert!(f.rows().is_empty());

    let e = f.add(s, d, None, true).unwrap();
    // 같은 추가를 다시 보내도 한 줄이다
    assert!(f.add(s, d, None, true).is_err());
    // 환불액이 음수라 취소 전체가 되돌아간다
    assert!(f.cancel(e, Some(90_000), adj("2026-09-10")).is_err());
    assert_eq!(f.kinds(), ["ADD"]);

    f.cancel(e, None, None).unwrap();
    assert!(f.cancel(e, None, None).is_err(), "이미 취소된 수강");
    assert_eq!(f.kinds(), ["ADD", "CANCEL"]);
}

#[test]
fn 최초_명단과_복사와_금액수정은_대상이_아니다() {
    let f = F::new();
    let d = f.dept("로봇과학", "A반");
    let (a, b) = (f.student(1, "김가명"), f.student(2, "박가명"));

    let e = f.add(a, d, None, false).unwrap();
    f.upload(&[(b, d)], false);
    let fees = [Fee { item_code: "INSTRUCTOR".into(), amount: 30_000 }];
    f.db.write(|c| repo::enrollment::update_fees(c, e, &fees, "조정", &f.items)).unwrap();
    let 새 = f.workspace("10월", "2026-10-01", "2026-10-31");
    let copy = WorkspaceCopyInput {
        source_workspace_id: f.ws,
        departments: true,
        enrollments: true,
    };
    f.db.write(|c| repo::workspace_copy::run(c, 새, &copy, &f.items)).unwrap();
    f.db.write(|c| repo::enrollment::delete_all(c, f.ws)).unwrap();

    let n: i64 = f
        .db
        .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM enroll_notice", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn 업로드에서_고르면_새로_생긴_수강만_적는다() {
    let f = F::new();
    let d = f.dept("로봇과학", "A반");
    let (a, b) = (f.student(1, "김가명"), f.student(2, "박가명"));
    f.add(a, d, None, false).unwrap();

    f.upload(&[(a, d), (b, d)], true);
    let rows = f.rows();
    assert_eq!(rows.len(), 1, "이미 수강 중인 학생은 변동이 아니다");
    assert_eq!((rows[0].name.as_str(), rows[0].kind.as_str()), ("박가명", "ADD"));
}

#[test]
fn 취소와_재수강은_서로_다른_사건이고_지난_기록은_변경됨이다() {
    let f = F::new();
    let d = f.dept("로봇과학", "A반");
    let s = f.student(1, "김가명");
    let e = f.add(s, d, None, true).unwrap();
    f.set(&[f.rows()[0].id], "DONE");
    f.cancel(e, None, None).unwrap();
    f.add(s, d, None, true).unwrap();

    let rows = f.rows();
    assert_eq!(f.kinds(), ["ADD", "CANCEL", "ADD"]);
    assert_eq!(rows.iter().map(|r| r.changed).collect::<Vec<_>>(), [true, true, false]);
    assert_eq!(rows[0].status, "DONE", "지난 기록의 상태를 저절로 바꾸지 않는다");
    assert_eq!(rows[1].status, "PENDING");

    // 되돌리기도 새 '추가'다
    let 둘 = f.add(f.student(2, "박가명"), d, None, false).unwrap();
    f.cancel(둘, None, None).unwrap();
    f.restore(둘);
    assert_eq!(f.kinds()[3..], ["CANCEL", "ADD"]);

    // 명단을 통째로 지우면 남은 '추가'는 지금 상태와 맞지 않는다
    f.db.write(|c| repo::enrollment::delete_all(c, f.ws)).unwrap();
    assert!(f.rows()[2].changed && f.rows()[4].changed);
}

#[test]
fn 숨긴_동안의_변동은_따로_두고_켜고_꺼도_상태가_그대로다() {
    let f = F::new();
    let d = f.dept("로봇과학", "A반");
    f.add(f.student(1, "김가명"), d, None, true).unwrap();
    f.feature(false);
    f.add(f.student(2, "박가명"), d, None, true).unwrap();
    f.feature(true);
    f.add(f.student(3, "이가명"), d, None, true).unwrap();

    let rows = f.rows();
    assert_eq!(
        rows.iter().map(|r| r.status.as_str()).collect::<Vec<_>>(),
        ["PENDING", "HELD", "PENDING"]
    );
    // 다른 작업공간에서 볼 때 HELD 는 미안내로 세지 않는다
    let 새 = f.workspace("10월", "2026-10-01", "2026-10-31");
    let others = f.db.read(|c| notice::list(c, 새)).unwrap().others;
    assert_eq!(others.len(), 1);
    assert_eq!((others[0].workspace_id, others[0].pending), (f.ws, 2));

    f.set(&[rows[1].id], "PENDING");
    assert_eq!(f.rows()[1].status, "PENDING");
}

#[test]
fn 완료_시각은_처음_것을_지키고_되돌리면_지운다() {
    let f = F::new();
    let d = f.dept("로봇과학", "A반");
    for i in 1..=2 {
        f.add(f.student(i, "김가명"), d, None, true).unwrap();
    }
    let ids: Vec<i64> = f.rows().iter().map(|r| r.id).collect();
    f.set(&ids[..1], "DONE");
    assert!(f.rows()[0].done_at.is_some());
    f.db.write(|c| {
        c.execute("UPDATE enroll_notice SET done_at = '2026-09-01 09:00:00' WHERE id = ?1", [ids[0]])?;
        Ok(())
    })
    .unwrap();

    assert_eq!(f.set(&ids, "DONE"), 1, "일괄 완료 — 이미 완료한 것은 세지 않는다");
    assert_eq!(f.rows()[0].done_at.as_deref(), Some("2026-09-01 09:00:00"));
    assert!(f.rows()[1].done_at.is_some());

    f.set(&ids[..1], "PENDING");
    f.set(&ids[1..], "SKIP");
    assert!(f.rows().iter().all(|r| r.done_at.is_none()));
    assert!(f.db.write(|c| notice::set_status(c, &ids, "HELD")).is_err());
}

#[test]
fn 안내_처리는_자료판과_정산을_바꾸지_않는다() {
    let f = F::new();
    let d = f.dept("로봇과학", "A반");
    f.add(f.student(1, "김가명"), d, None, true).unwrap();
    f.db.write(|c| repo::settle::generate(c, f.ws)).unwrap();
    let state = || f.db.read(|c| repo::settle::status(c, f.ws)).unwrap().state;
    let before = f.version();
    assert_eq!(state(), "FRESH");

    let id = f.rows()[0].id;
    f.db.read(|c| notice::compose(c, &[id])).unwrap();
    f.set(&[id], "DONE");
    f.set(&[id], "PENDING");
    f.db.write(|c| repo::setting::set(c, "notice.template.add", "바꾼 문구")).unwrap();

    assert_eq!(f.version(), before);
    assert_eq!(state(), "FRESH");
}

#[test]
fn 다시_열어도_백업을_되돌려도_안내_상태가_남는다() {
    let dir = std::env::temp_dir().join("afterschool-notice-persist");
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("afterschool.db");

    let f = F::with(Db::open(&path).unwrap());
    let d = f.dept("로봇과학", "A반");
    f.add(f.student(1, "김가명"), d, None, true).unwrap();
    let id = f.rows()[0].id;
    f.set(&[id], "DONE");
    f.db.write(|c| repo::setting::set(c, "notice.template.add", "바꾼 문구")).unwrap();
    let done = f.rows()[0].done_at.clone();
    let backup = f.db.backup(BackupKind::Manual).unwrap();
    let ws = f.ws;
    drop(f);

    let db = Db::open(&path).unwrap();
    let 확인 = || {
        let r = db.read(|c| notice::list(c, ws)).unwrap().rows.remove(0);
        assert_eq!((r.status.as_str(), r.done_at), ("DONE", done.clone()));
        let t = db.read(|c| repo::setting::get(c, "notice.template.add")).unwrap();
        assert_eq!(t.as_deref(), Some("바꾼 문구"));
    };
    확인();
    db.write(|c| notice::set_status(c, &[id], "PENDING")).unwrap();
    db.restore(std::path::Path::new(&backup.path)).unwrap();
    확인();
}

#[test]
fn 설정한_적이_없으면_숨긴_것으로_보고_저장한_값이_있으면_그_값을_따른다() {
    let f = F::with(Db::open_memory().unwrap());
    let d = f.dept("로봇과학", "A반");
    let 전 = f.version();
    f.add(f.student(1, "김가명"), d, None, true).unwrap();
    let 판 = f.version();
    assert!(판 > 전);
    f.feature(true);
    f.add(f.student(2, "박가명"), d, None, true).unwrap();
    f.feature(false);
    f.add(f.student(3, "이가명"), d, None, true).unwrap();
    assert_eq!(
        f.rows().iter().map(|r| r.status.as_str()).collect::<Vec<_>>(),
        ["HELD", "PENDING", "HELD"]
    );
    // 켜고 끄는 것만으로는 자료판이 오르지 않는다
    let 뒤 = f.version();
    f.feature(true);
    assert_eq!(f.version(), 뒤);
}
