#![allow(non_snake_case)]
//! 학생 연락처 시험 (v0.1.16).
//!
//! 지키려는 것 넷.
//!
//! 1. **올렸다고 지워지지 않는다** — 열이 없거나 빈 칸이면 기존 연락처가 남는다.
//! 2. **0 을 지어내지 않는다** — 숫자로 바뀐 번호는 검토로 돌리고 학생 줄은 살린다.
//! 3. **고른 때만 내보낸다** — 다른 Excel 파일에는 연락처가 없다.
//! 4. **회계와 무관하다** — 연락처를 고쳐도 정산은 최신 그대로다.
//!
//! 이름과 번호는 모두 지어낸 것이다.

use std::path::{Path, PathBuf};

use calamine::{open_workbook_auto, Reader};
use rust_xlsxwriter::{Format, Workbook};

use crate::db::backup::BackupKind;
use crate::db::Db;
use crate::domain::Program;
use crate::excel::{self, read, write, ContactSummary, ImportPreview};
use crate::model::{
    DepartmentInput, EnrollmentInput, Fee, Student, StudentFilter, StudentInput, WorkspaceInput,
};
use crate::repo;

const 주: &str = "010-0000-0001";
const 보조: &str = "02-000-0002";

struct F {
    db: Db,
    dir: PathBuf,
    year: i64,
    a: i64,
}

fn 입력(name: &str) -> StudentInput {
    StudentInput {
        grade: 3,
        class_no: "1".into(),
        student_no: 1,
        name: name.into(),
        note: None,
    }
}

impl F {
    /// 연락처 두 칸이 있는 학생 한 명. 파일 DB 라 백업도 시험할 수 있다.
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("afterschool-contact-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("afterschool.db")).unwrap();
        let (year, a) = db
            .write(|c| {
                let year = repo::year::create_year(c, 2027, "2027학년도")?;
                let a = repo::student::create(c, year, &입력("김가명"))?;
                Ok((year, a))
            })
            .unwrap();
        let f = Self { db, dir, year, a };
        f.연락처(주, 보조);
        f
    }

    fn 연락처(&self, p: &str, p2: &str) {
        self.db
            .write(|c| repo::student::contact_set(c, self.a, p, p2))
            .unwrap();
    }

    fn 학생(&self, no: i64) -> Student {
        self.db
            .read(|c| repo::student::list(c, self.year, &StudentFilter::default()))
            .unwrap()
            .into_iter()
            .find(|s| s.student_no == no)
            .unwrap()
    }

    fn 올린다(&self, path: &Path) -> ImportPreview {
        let (preview, staged) = self
            .db
            .read(|c| excel::preview_students_in(c, self.year, path))
            .unwrap();
        self.db
            .write(|c| excel::commit(c, staged, self.year, None))
            .unwrap();
        preview
    }

    fn 파일(&self, head: &[&str], rows: &[&[&str]]) -> PathBuf {
        let path = self.dir.join("올릴파일.xlsx");
        let rows: Vec<Vec<String>> = rows
            .iter()
            .map(|r| r.iter().map(|v| v.to_string()).collect())
            .collect();
        write::write_sheet(&path, "학생정보", head, &rows, &[], None).unwrap();
        path
    }
}

fn 셈(p: &ImportPreview) -> (usize, usize, usize) {
    let ContactSummary { apply, review, renamed } = p.contact.clone().unwrap();
    (apply, review, renamed)
}

/// 파일의 모든 장 · 모든 칸을 이어 붙인다.
fn 모든글(path: &str) -> String {
    let mut wb = open_workbook_auto(path).unwrap();
    let names = wb.sheet_names().to_vec();
    let mut out = String::new();
    for n in names {
        for row in wb.worksheet_range(&n).unwrap().rows() {
            for c in row {
                out.push_str(&read::text(c));
                out.push('|');
            }
        }
    }
    out
}

#[test]
fn 연락처를_넣고_고치고_지운다() {
    let f = F::new("crud");
    f.연락처("01000000003", "");
    let s = f.학생(1);
    assert_eq!((s.phone.as_str(), s.phone2.as_str()), ("010-0000-0003", ""));

    // 이름만 고치는 저장은 연락처를 건드리지 않는다
    f.db.write(|c| repo::student::update(c, f.a, &입력("김새명"))).unwrap();
    assert_eq!(f.학생(1).phone, "010-0000-0003");

    // 못 읽는 값은 막고, 오류 문구에 입력값을 되풀이하지 않는다
    let e = f
        .db
        .write(|c| repo::student::contact_set(c, f.a, "어머니", ""))
        .unwrap_err();
    assert!(!format!("{e:?}").contains("어머니"));
    assert_eq!(f.학생(1).phone, "010-0000-0003");
}

#[test]
fn 옛_양식이나_빈_칸을_올려도_연락처가_남는다() {
    let f = F::new("keep");
    let 옛양식 = f.파일(
        &["학년", "반", "번호", "이름", "비고"],
        &[&["3", "1", "1", "김가명", "메모"], &["3", "1", "2", "이가명", ""]],
    );
    let p = f.올린다(&옛양식);
    assert_eq!((p.ok_count, 셈(&p)), (2, (0, 0, 0)));
    let s = f.학생(1);
    assert_eq!((s.phone.as_str(), s.phone2.as_str(), s.note.as_str()), (주, 보조, "메모"));
    assert_eq!(f.학생(2).phone, "", "연락처 없이도 등록된다");

    let 빈칸 = f.파일(
        &["학년", "반", "번호", "이름", "연락처", "보조 연락처"],
        &[&["3", "1", "1", "김가명", "", " "], &["3", "1", "2", "이가명", "01000000004", ""]],
    );
    let p = f.올린다(&빈칸);
    assert_eq!(셈(&p), (1, 0, 0));
    assert_eq!((f.학생(1).phone.as_str(), f.학생(1).phone2.as_str()), (주, 보조));
    assert_eq!(f.학생(2).phone, "010-0000-0004", "'연락처' 열도 주 연락처로 읽는다");
}

#[test]
fn 숫자로_바뀐_번호는_그_칸만_두고_검토로_알린다() {
    let f = F::new("number");
    let path = f.dir.join("숫자.xlsx");
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (c, h) in ["학년", "반", "번호", "이름", "주 연락처", "보조 연락처"].iter().enumerate() {
        sheet.write_string(0, c as u16, *h).unwrap();
    }
    for (c, v) in ["3", "1", "1", "김가명"].iter().enumerate() {
        sheet.write_string(1, c as u16, *v).unwrap();
    }
    // 화면에는 010-0000-0009 로 보이지만 저장된 값은 1000000009 다
    let shown = Format::new().set_num_format("000-0000-0000");
    sheet.write_number_with_format(1, 4, 1_000_000_009.0, &shown).unwrap();
    sheet.write_string(1, 5, "0200000005").unwrap();
    book.save(&path).unwrap();

    let p = f.올린다(&path);
    assert_eq!((p.ok_count, p.errors.len()), (1, 0), "학생 줄은 살린다");
    assert_eq!(셈(&p), (1, 1, 0));
    assert_eq!(p.warnings[0].row, 2);
    assert!(p.warnings[0].reason.contains("앞자리 0"));
    let s = f.학생(1);
    assert_eq!(s.phone, 주, "검토로 돌린 칸은 기존 값이 남는다");
    assert_eq!(s.phone2, "02-0000-0005", "읽힌 칸은 반영한다");
}

#[test]
fn 이름이_달라지는데_연락처가_남으면_알려_준다() {
    let f = F::new("renamed");
    let head = ["학년", "반", "번호", "이름", "주 연락처", "보조 연락처"];
    // 두 칸을 다 새로 주면 남는 번호가 없다
    let path = f.파일(&head, &[&["3", "1", "1", "박가명", "01000000006", "01000000007"]]);
    let (p, _) = f.db.read(|c| excel::preview_students_in(c, f.year, &path)).unwrap();
    assert_eq!(셈(&p), (1, 0, 0));

    let path = f.파일(&head, &[&["3", "1", "1", "박가명", "01000000006", ""]]);
    let p = f.올린다(&path);
    assert_eq!(셈(&p), (1, 0, 1), "보조 연락처는 전 학생 것이 남는다");
    assert!(p.warnings[0].reason.contains("이름이 달라집니다"));
    assert_eq!(f.학생(1).phone2, 보조);
}

#[test]
fn 이름이_달라진_자리의_연락처는_사람이_골라야_저장된다() {
    let f = F::new("renamed-pick");
    let head = ["학년", "반", "번호", "이름", "주 연락처"];
    let path = f.파일(&head, &[&["3", "1", "1", "박가명", ""]]);
    let stage = || f.db.read(|c| excel::preview_students_in(c, f.year, &path)).unwrap().1;

    assert!(excel::settle_renamed(stage(), None).is_err(), "고르지 않으면 저장하지 않는다");
    let save = |clear| {
        let staged = excel::settle_renamed(stage(), Some(clear)).unwrap();
        f.db.write(|c| excel::commit(c, staged, f.year, None)).unwrap();
        let s = f.학생(1);
        (s.phone, s.phone2)
    };
    assert_eq!(save(true), (String::new(), String::new()), "전 학생 번호가 남지 않는다");

    f.연락처(주, 보조);
    let path = f.파일(&head, &[&["3", "1", "1", "박새명", ""]]);
    let staged = f.db.read(|c| excel::preview_students_in(c, f.year, &path)).unwrap().1;
    let staged = excel::settle_renamed(staged, Some(false)).unwrap();
    f.db.write(|c| excel::commit(c, staged, f.year, None)).unwrap();
    assert_eq!(f.학생(1).phone, 주, "개명이면 그대로 둔다");
}

#[test]
fn 오류와_경고_목록에는_연락처를_옮겨_적지_않는다() {
    let f = F::new("issues");
    let head = ["학년", "반", "번호", "이름", "주 연락(비상)처", "보조 연락처", "연락처", "학부모 전화번호"];
    let path = f.파일(
        &head,
        &[
            &["3", "1", "0", "이가명", "01000000008", "", "01000000018", "01000000028"],
            &["3", "1", "1", "박가명", "1000000009", "0200000009", "01000000019", ""],
        ],
    );
    let (p, _) = f.db.read(|c| excel::preview_students_in(c, f.year, &path)).unwrap();
    assert_eq!((p.errors.len(), p.warnings.len()), (1, 1));
    let issues: Vec<_> = p.errors.iter().chain(&p.warnings).cloned().collect();
    let out = excel::export_issues(&issues, &p.headers, &f.dir).unwrap();
    let text = 모든글(&out.path);
    assert!(text.contains("이가명") && text.contains("(연락처 생략)"));
    for v in ["01000000008", "1000000009", "0200000009", "0100000001", "0100000002", 주] {
        assert!(!text.contains(v), "연락처가 오류 목록에 남았다");
    }
}

#[test]
fn 양식의_연락처_열은_글자_서식이다() {
    let f = F::new("template");
    let made = excel::template("students", &[], &f.dir).unwrap();
    let (p, _) = excel::preview_students(Path::new(&made.path)).unwrap();
    assert_eq!((p.ok_count, p.warnings.len()), (1, 0));
    assert!(p.headers.ends_with(&["주 연락처".into(), "보조 연락처".into()]));

    let mut zip = zip::ZipArchive::new(std::fs::File::open(&made.path).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("xl/worksheets/sheet1.xml").unwrap(), &mut xml)
        .unwrap();
    // 서식 번호 49 가 '@'(글자)다. 빈 칸에도 걸리도록 열 자체에 서식이 있어야 한다.
    let col = xml.split("<col ").find(|c| c.starts_with("min=\"6\"")).unwrap();
    let style: usize = col.split("style=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
    let mut styles = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("xl/styles.xml").unwrap(), &mut styles).unwrap();
    let xfs = styles.split("<cellXfs").nth(1).unwrap();
    assert!(xfs.split("<xf ").nth(style + 1).unwrap().starts_with("numFmtId=\"49\""));
}

#[test]
fn 내려받기는_고른_때만_연락처를_넣고_그대로_다시_올라간다() {
    let f = F::new("export");
    let 낸다 = |with: bool| {
        f.db.read(|c| {
            excel::export_students(c, f.year, &StudentFilter::default(), with, &[], &f.dir)
        })
        .unwrap()
        .path
    };
    let 기본 = 모든글(&낸다(false));
    assert!(!기본.contains(주) && !기본.contains(보조) && !기본.contains("연락처"));

    let path = 낸다(true);
    let 포함 = 모든글(&path);
    assert!(포함.contains(주) && 포함.contains(보조));

    f.연락처("", "");
    f.올린다(Path::new(&path));
    assert_eq!((f.학생(1).phone.as_str(), f.학생(1).phone2.as_str()), (주, 보조));
}

#[test]
fn 연락처를_고쳐도_정산은_그대로이고_다른_파일에_연락처가_없다() {
    let f = F::new("settle");
    let items = f.db.read(repo::cost_items).unwrap();
    let ws = f
        .db
        .write(|c| {
            let ws = repo::year::create_workspace(
                c,
                f.year,
                &WorkspaceInput {
                    name: "1기".into(),
                    start_date: "2027-04-01".into(),
                    end_date: "2027-04-30".into(),
                    note: None,
                },
            )?;
            let d = repo::department::create(
                c,
                ws,
                &DepartmentInput {
                    name: "로봇과학".into(),
                    class_name: Some("A반".into()),
                    teacher: None,
                    days: Some("월".into()),
                    note: None,
                    fees: vec![Fee { item_code: "INSTRUCTOR".into(), amount: 30_000 }],
                    capacity: None,
                    allowed_grades: Vec::new(),
                    custom_sessions: 0,
                },
            )?;
            repo::enrollment::create(
                c,
                ws,
                &EnrollmentInput {
                    student_id: f.a,
                    department_id: d,
                    fees: Vec::new(),
                    reason: None,
                },
                &items,
            )?;
            repo::settle::generate(c, ws)?;
            Ok(ws)
        })
        .unwrap();

    // 자료판 · 정산 상태 · 이력 줄 수
    let 회계 = || {
        f.db.read(|c| {
            let v: (i64, i64, i64) = c.query_row(
                "SELECT (SELECT data_version FROM academic_year WHERE id = ?1),
                        (SELECT data_version FROM workspace WHERE id = ?2),
                        (SELECT COUNT(*) FROM change_log)",
                rusqlite::params![f.year, ws],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            Ok((v, repo::settle::status(c, ws)?.state))
        })
        .unwrap()
    };
    let before = 회계();
    assert_eq!(before.1, "FRESH");
    f.연락처("01000000008", "");
    f.연락처(주, 보조);
    let path = f.파일(
        &["학년", "반", "번호", "이름", "연락처"],
        &[&["3", "1", "1", "김가명", 주]],
    );
    f.올린다(&path);
    assert_eq!(회계(), before);

    // 학생 이름이 나오는 업무파일을 실제로 만들어 훑는다
    let dir = &f.dir;
    let made = f
        .db
        .read(|c| {
            use excel::admin;
            let report = repo::settle::self_pay_report(c, ws, &items)?;
            let voucher = repo::settle::program_rows(c, ws, Program::Voucher, &items)?;
            Ok(vec![
                excel::export_enrollments(c, ws, &items, &Default::default(), &["수강"], dir)?,
                excel::export_fee_report(c, ws, &items, &Default::default(), &["징수"], "", dir)?,
                excel::export_eligibility(c, f.year, "VOUCHER", &[], dir)?,
                excel::export_departments(c, ws, &items, &["부서"], dir)?,
                excel::export_capacity(c, ws, &["정원"], dir)?,
                admin::write_self_pay(&report, &items, &["부담"], dir)?,
                admin::write_program(&voucher, &items, "이용권", true, &["지원"], dir)?,
                excel::settle_detail::export(c, ws, repo::settle_detail::DetailKind::SelfPay, dir)?,
            ])
        })
        .unwrap();
    for m in made {
        let all = 모든글(&m.path);
        assert!(!all.contains(주) && !all.contains(보조) && !all.contains("연락처"), "{}", m.name);
    }
}

#[test]
fn 연락처는_백업과_복원에_함께_간다() {
    let f = F::new("backup");
    let b = f.db.backup(BackupKind::Manual).unwrap();
    f.연락처("", "");
    f.db.restore(Path::new(&b.path)).unwrap();
    assert_eq!((f.학생(1).phone.as_str(), f.학생(1).phone2.as_str()), (주, 보조));
}
