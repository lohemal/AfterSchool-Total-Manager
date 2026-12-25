//! 수강료 자동 계산 시험 (v0.1.15). 학생은 모두 가명이다.
//!
//! 2026-10-05(월) ~ 10-30(금): 화요일 6·13·20·27, 목요일 8·15·22·29 — 각 4회.

use super::*;
use crate::db::Db;
use crate::model::{
    DeltaRegister, EligibilityInput, EnrollmentInput, FeePick, StudentInput, WorkspaceCopyInput,
    WorkspaceInput,
};
use crate::repo::refund_adjust::RefundAdjustInput;
use crate::repo::refund_fund::RefundFundInput;

const 강사료: &str = "INSTRUCTOR";
const 수용비: &str = "OPERATION";
const 교재비: &str = "TEXTBOOK";
const 재료비: &str = "MATERIAL";
use Unit::*;

struct T {
    db: Db,
    year: i64,
    ws: i64,
    items: Vec<CostItem>,
}

fn fee(code: &str, amount: i64) -> Fee {
    Fee { item_code: code.into(), amount }
}

fn rule(code: &str, unit: Unit, unit_price: i64) -> FeeRule {
    FeeRule { item_code: code.into(), unit, unit_price }
}

fn setting(rules: Vec<FeeRule>, days: &[(&str, i64)]) -> FeeSetting {
    FeeSetting {
        rules,
        day_sessions: days
            .iter()
            .map(|(d, n)| DaySessions { day: (*d).into(), sessions: *n })
            .collect(),
    }
}

fn input(name: &str, class: &str, days: &str, fees: Vec<Fee>) -> DepartmentInput {
    DepartmentInput {
        name: name.into(),
        class_name: Some(class.into()),
        teacher: None,
        days: Some(days.into()),
        note: None,
        fees,
        capacity: None,
        allowed_grades: Vec::new(),
        custom_sessions: 0,
    }
}

impl T {
    fn new() -> Self {
        let db = Db::open_memory().unwrap();
        let year = db.write(|c| repo::year::create_year(c, 2026, "2026학년도")).unwrap();
        db.write(|c| {
            repo::policy::save(c, year, "VOUCHER", 10_000, false, "", &[])?;
            repo::policy::save(c, year, "FREE_VOUCHER", 0, false, "", &[])
        })
        .unwrap();
        let items = db.read(|c| repo::cost_items(c)).unwrap();
        let mut t = Self { db, year, ws: 0, items };
        t.ws = t.workspace("10월", "2026-10-05", "2026-10-30");
        t
    }

    fn workspace(&self, name: &str, s: &str, e: &str) -> i64 {
        self.db
            .write(|c| {
                repo::year::create_workspace(
                    c,
                    self.year,
                    &WorkspaceInput { name: name.into(), start_date: s.into(), end_date: e.into(), note: None },
                )
            })
            .unwrap()
    }

    fn dept(&self, ws: i64, name: &str, class: &str, days: &str, fees: Vec<Fee>, s: FeeSetting) -> i64 {
        self.db
            .write(|c| save_department(c, ws, None, &input(name, class, days, fees), Some(&s)))
            .unwrap()
    }

    fn row(&self, ws: i64, dept: i64) -> DeptCalc {
        let r = self.db.read(|c| preview(c, ws)).unwrap();
        r.rows.into_iter().find(|r| r.department_id == dept).unwrap()
    }

    fn calc(&self, dept: i64, code: &str) -> Option<i64> {
        self.row(self.ws, dept).items.iter().find(|i| i.item_code == code).unwrap().calculated
    }

    fn pick(&self, dept: i64) -> FeeCalcPick {
        FeeCalcPick {
            department_id: dept,
            expected: self
                .row(self.ws, dept)
                .items
                .iter()
                .filter_map(|i| i.calculated.map(|a| fee(&i.item_code, a)))
                .collect(),
        }
    }

    fn fees(&self, dept: i64) -> Vec<i64> {
        self.db
            .read(|c| repo::department::fees_of(c, dept))
            .unwrap()
            .iter()
            .map(|f| f.amount)
            .collect()
    }

    fn closure(&self, date: &str) {
        self.db.write(|c| custom_fee::closure_add(c, self.ws, date, "재량휴업일")).unwrap();
    }

    fn enroll(&self, no: i64, dept: i64, voucher: bool) -> i64 {
        self.db
            .write(|c| {
                let s = repo::student::create(
                    c,
                    self.year,
                    &StudentInput {
                        grade: 3,
                        class_no: "1".into(),
                        student_no: no,
                        name: format!("가명{no}"),
                        note: None,
                    },
                )?;
                if voucher {
                    repo::eligibility::create(
                        c,
                        self.year,
                        &EligibilityInput {
                            student_id: s,
                            program: "VOUCHER".into(),
                            valid_from: None,
                            valid_to: None,
                            note: None,
                        },
                    )?;
                }
                repo::enrollment::create(
                    c,
                    self.ws,
                    &EnrollmentInput { student_id: s, department_id: dept, fees: Vec::new(), reason: None },
                    &self.items,
                )
            })
            .unwrap()
    }

    fn charge(&self, e: i64) -> i64 {
        self.db
            .read(|c| {
                Ok(c.query_row(
                    "SELECT SUM(amount) FROM charge WHERE enrollment_id = ?1",
                    [e],
                    |r| r.get(0),
                )?)
            })
            .unwrap()
    }

    fn state(&self) -> String {
        self.db.read(|c| repo::settle::status(c, self.ws)).unwrap().state
    }

    fn generate(&self) {
        self.db.write(|c| repo::settle::generate(c, self.ws)).unwrap();
    }

    fn count(&self, table: &str) -> i64 {
        self.db
            .read(|c| Ok(c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?))
            .unwrap()
    }
}

/// 요구사항 A-17 의 금액표.
#[test]
fn 단가표_사례의_금액이_맞는다() {
    // (단위, 단가, 횟수, 차시, 기대)
    for (unit, price, classes, sessions, want) in [
        (PerTwoSessions, 7_000, 4, 8, 28_000),
        (PerSession, 3_500, 8, 8, 28_000),
        (PerSession, 4_000, 8, 8, 32_000),
        (PerSession, 150, 8, 8, 1_200),
        (PerTwoSessions, 300, 4, 8, 1_200),
        (PerClass, 5_500, 4, 8, 22_000),
        (PerClass, 7_000, 4, 8, 28_000),
        (PerSession, 3_500, 6, 6, 21_000),
        (PerSession, 3_500, 10, 10, 35_000),
        (PerTwoSessions, 7_000, 7, 7, 24_500),
    ] {
        assert_eq!(amount_of(unit, price, classes, sessions), Ok(want), "{unit:?} {price}");
    }
    // 1원 미만은 저장하지 않고 알린다
    assert!(amount_of(PerTwoSessions, 7_001, 7, 7).unwrap_err().contains("1원 미만"));
    assert!(amount_of(PerSession, i64::MAX, 2, 2).is_err());
}

/// 주 1회 2차시와 주 2회 1차시는 둘 다 8차시지만 수업 횟수는 4회 · 8회다.
#[test]
fn 실제_달력으로_횟수와_차시를_따로_센다() {
    let t = T::new();
    let once = t.dept(
        t.ws,
        "로봇과학",
        "A",
        "화",
        vec![fee(교재비, 9_900)],
        setting(
            vec![
                rule(강사료, PerTwoSessions, 7_000),
                rule(수용비, PerTwoSessions, 300),
                rule(재료비, PerClass, 5_500),
            ],
            &[("화", 2)],
        ),
    );
    let r = t.row(t.ws, once);
    assert_eq!((r.classes, r.sessions), (4, 8));
    assert_eq!(t.calc(once, 강사료), Some(28_000));
    assert_eq!(t.calc(once, 수용비), Some(1_200));
    assert_eq!(t.calc(once, 재료비), Some(22_000));
    assert_eq!(t.calc(once, 교재비), None, "수기 항목은 계산하지 않는다");
    assert_eq!(r.new_total, 28_000 + 1_200 + 22_000 + 9_900);

    let twice = t.dept(
        t.ws,
        "바이올린",
        "A",
        "화,목",
        vec![],
        setting(vec![rule(강사료, PerSession, 4_000)], &[("화", 1), ("목", 1)]),
    );
    let r = t.row(t.ws, twice);
    assert_eq!((r.classes, r.sessions), (8, 8));
    assert_eq!(t.calc(twice, 강사료), Some(32_000));

    // 요일마다 차시가 다르다: 화 2 · 목 1 → 12차시
    let mixed = t.dept(
        t.ws,
        "미술",
        "A",
        "화,목",
        vec![],
        setting(vec![rule(강사료, PerSession, 3_500)], &[("화", 2), ("목", 1)]),
    );
    assert_eq!(t.row(t.ws, mixed).sessions, 12);
}

/// 3주 · 5주 · 월 중간 시작과 끝.
#[test]
fn 기간이_다르면_달력대로_다르게_센다() {
    let t = T::new();
    for (s, e, classes) in [
        ("2026-10-05", "2026-10-23", 3),
        ("2026-09-01", "2026-09-30", 5),
        ("2026-10-07", "2026-10-26", 2),
    ] {
        let ws = t.workspace(s, s, e);
        let d = t.dept(ws, "로봇과학", "A", "화", vec![], setting(vec![rule(강사료, PerTwoSessions, 7_000)], &[("화", 2)]));
        let r = t.row(ws, d);
        assert_eq!((r.classes, r.sessions), (classes, classes * 2), "{s}~{e}");
    }
}

/// 휴업일은 한 번만 빠지고, 맞춤형 강사료와 같은 수업일을 센다. 휴강·보강도 그대로 쓴다.
#[test]
fn 휴업일과_수업일_예외를_맞춤형_강사료와_똑같이_센다() {
    let t = T::new();
    let d = t.dept(
        t.ws,
        "로봇과학",
        "A",
        "화",
        vec![fee(강사료, 28_000)],
        setting(vec![rule(강사료, PerTwoSessions, 7_000)], &[("화", 2)]),
    );
    t.closure("2026-10-13");
    t.closure("2026-10-14"); // 수업이 없는 수요일 — 영향 없음
    let r = t.row(t.ws, d);
    assert_eq!((r.planned_days, r.closed_days, r.classes, r.sessions), (4, 1, 3, 6));
    assert_eq!(t.calc(d, 강사료), Some(21_000), "8차시 예정 중 2차시 휴업");
    assert!(r.changed, "기준금액과 다르다고 알린다");
    assert_eq!(t.fees(d)[0], 28_000, "확정하기 전에는 그대로");

    // 같은 날을 휴강으로도 적어도 두 번 빠지지 않는다. 토요일 보강 1차시는 더해진다
    t.db.write(|c| {
        custom_fee::session_set(c, d, "2026-10-13", 0, "휴강")?;
        custom_fee::session_set(c, d, "2026-10-17", 1, "보강")
    })
    .unwrap();
    let r = t.row(t.ws, d);
    assert_eq!((r.classes, r.sessions, r.extra_days), (4, 7, 1));
    assert_eq!(t.calc(d, 강사료), Some(24_500));

    let custom = t.db.read(|c| custom_fee::report(c, t.ws, true)).unwrap();
    let days: Vec<_> = custom.rows[0].sessions_list.iter().map(|s| s.date.clone()).collect();
    assert_eq!(r.session_list.iter().map(|s| s.date.clone()).collect::<Vec<_>>(), days);
    assert_eq!(custom.summary.total_fee, 0, "맞춤형 강사료에는 섞이지 않는다");
}

#[test]
fn 계산할_수_없는_부서는_까닭을_알리고_반영하지_않는다() {
    let t = T::new();
    let r = || vec![rule(강사료, PerSession, 3_500)];
    let none = t.dept(t.ws, "수기부서", "", "화", vec![fee(강사료, 30_000)], FeeSetting::default());
    let no_day = t.dept(t.ws, "요일없음", "", "", vec![], setting(r(), &[]));
    let no_sess = t.dept(t.ws, "차시없음", "", "화,목", vec![], setting(r(), &[("화", 1)]));
    let glued = t.dept(t.ws, "붙은요일", "", "화목", vec![], setting(r(), &[("화", 1)]));
    let full = t.dept(t.ws, "긴요일", "", "화요일", vec![], setting(r(), &[("화", 1)]));
    assert!(!t.row(t.ws, none).has_rule && !t.row(t.ws, none).changed);
    assert!(t.row(t.ws, no_day).problem.unwrap().contains("요일이 없습니다"));
    assert!(t.row(t.ws, no_sess).problem.unwrap().contains("목요일"));
    assert!(t.row(t.ws, glued).problem.is_some(), "'화'만 세어 금액을 줄이지 않는다");
    assert!(t.row(t.ws, full).problem.is_none(), "'화요일'의 '일'은 일요일이 아니다");
    let e = t.db.write(|c| apply(c, t.ws, &[t_pick(no_day)])).unwrap_err();
    assert!(e.message.contains("요일없음"));
    assert_eq!(t.fees(none)[0], 30_000);
}

fn t_pick(department_id: i64) -> FeeCalcPick {
    FeeCalcPick { department_id, expected: Vec::new() }
}

/// 고른 부서의 기준금액만 바뀐다. 미리보기 · 설정 저장은 금액도 정산도 건드리지 않는다.
#[test]
fn 고른_부서만_반영하고_설정과_미리보기는_아무것도_바꾸지_않는다() {
    let t = T::new();
    let s = || setting(vec![rule(강사료, PerTwoSessions, 7_000)], &[("화", 2)]);
    let a = t.dept(t.ws, "로봇과학", "A", "화", vec![fee(강사료, 30_000), fee(교재비, 9_900)], FeeSetting::default());
    let b = t.dept(t.ws, "로봇과학", "B", "화", vec![fee(강사료, 30_000)], FeeSetting::default());
    let e = t.enroll(1, a, false);
    t.generate();
    let before_logs = t.count("change_log");

    t.db.write(|c| {
        save(c, a, &s())?;
        save(c, b, &s())
    })
    .unwrap();
    assert_eq!(t.state(), "FRESH", "계산 방법을 바꿔도 정산은 그대로");
    let _ = t.row(t.ws, a);
    assert_eq!((t.fees(a)[0], t.fees(b)[0], t.charge(e)), (30_000, 30_000, 39_900));
    assert_eq!(t.count("change_log"), before_logs + 2);

    // 본 금액과 다르면(그 사이 휴업일) 하나도 바꾸지 않는다
    let old = t.pick(a);
    t.closure("2026-10-13");
    assert!(t.db.write(|c| apply(c, t.ws, &[old])).unwrap_err().message.contains("다시 계산"));
    assert_eq!(t.fees(a)[0], 30_000);

    let pick = t.pick(a);
    let r = t.db.write(|c| apply(c, t.ws, &[pick])).unwrap();
    assert_eq!(r.department_ids, vec![a]);
    let fees = t.db.read(|c| repo::department::fees_of(c, a)).unwrap();
    assert_eq!(fee_of(&fees, 강사료), 21_000);
    assert_eq!(fee_of(&fees, 교재비), 9_900, "수기 교재비 보존");
    assert_eq!(t.fees(b)[0], 30_000, "고르지 않은 부서");
    assert_eq!(t.charge(e), 39_900, "학생 금액은 바뀌지 않는다");

    // 같은 값을 다시 반영하면 아무 일도 없다 — 정산이 까닭 없이 낡지 않는다
    t.generate();
    let pick = t.pick(a);
    assert!(t.db.write(|c| apply(c, t.ws, &[pick])).unwrap().department_ids.is_empty());
    assert_eq!(t.state(), "FRESH");
}

/// 기준금액 변경 → 기존 [부서금액 반영]으로 학생에게. 개별 조정 · 환불(재원 지정) ·
/// 추가징수가 있는 학생은 표시되어 빠지고, 기록은 하나도 사라지지 않는다.
#[test]
fn 학생_반영에서_조정과_환불이_있는_학생을_지킨다() {
    let t = T::new();
    let d = t.dept(
        t.ws,
        "로봇과학",
        "A",
        "화",
        vec![fee(강사료, 30_000)],
        setting(vec![rule(강사료, PerTwoSessions, 7_000)], &[("화", 2)]),
    );
    let plain = t.enroll(1, d, false);
    let refunded = t.enroll(2, d, true);
    let edited = t.enroll(3, d, false);
    let added = t.enroll(4, d, false);
    let cancelled = t.enroll(5, d, false);
    t.db.write(|c| {
        repo::refund_adjust::create(
            c,
            &RefundAdjustInput {
                enrollment_id: refunded,
                refunds: vec![fee(강사료, 7_300)],
                occurred_on: "2026-10-20".into(),
                note: "휴강".into(),
                funds: vec![RefundFundInput { item_code: 강사료.into(), voucher: 300, free_voucher: 0 }],
            },
        )?;
        repo::enrollment::update_fees(c, edited, &[fee(강사료, 15_000)], "감면", &t.items)?;
        repo::adjustment::update_fees_with_delta(
            c,
            added,
            &[fee(강사료, 33_000)],
            "추가",
            &DeltaRegister { register: true, occurred_on: Some("2026-10-20".into()), note: Some("추가".into()) },
            &t.items,
        )?;
        repo::enrollment::cancel(c, cancelled, Some(&[fee(강사료, 12_000)]), "취소", &t.items)
    })
    .unwrap();
    t.generate();
    let pick = t.pick(d);
    t.db.write(|c| apply(c, t.ws, &[pick])).unwrap();

    let diffs = t.db.read(|c| repo::enrollment::fee_diff(c, t.ws, Some(d), &t.items)).unwrap();
    let safe: Vec<FeePick> = diffs
        .iter()
        .filter(|x| !x.is_protected)
        .map(|x| FeePick { enrollment_id: x.enrollment_id, item_code: x.item_code.clone() })
        .collect();
    assert_eq!(safe.iter().map(|p| p.enrollment_id).collect::<Vec<_>>(), vec![plain]);
    assert!(diffs.iter().find(|x| x.enrollment_id == refunded).unwrap().is_protected);
    assert!(diffs.iter().find(|x| x.enrollment_id == added).unwrap().is_protected);

    let kept = (t.count("billing_adjustment"), t.count("billing_adjustment_fund"));
    // 화면 자료가 옛것이라 보호할 수강까지 골라 보내도 서버가 지금 자료로 걸러 낸다
    let all: Vec<FeePick> = diffs
        .iter()
        .map(|x| FeePick { enrollment_id: x.enrollment_id, item_code: x.item_code.clone() })
        .collect();
    let left = t
        .db
        .read(|c| repo::enrollment::drop_protected(c, t.ws, d, &all, &t.items))
        .unwrap();
    assert_eq!(left.iter().map(|p| p.enrollment_id).collect::<Vec<_>>(), vec![plain]);
    let r = t
        .db
        .write(|c| {
            repo::enrollment::apply_fees(c, t.ws, None, "GUARDED", &all, "수강료 일괄 계산", &t.items)
        })
        .unwrap();
    assert_eq!((r.enrollments, r.kept), (1, 3));
    let r = t
        .db
        .write(|c| repo::enrollment::apply_fees(c, t.ws, None, "GUARDED", &safe, "", &t.items))
        .unwrap();
    assert_eq!((r.enrollments, r.kept), (0, 0), "고르지 않은 수강은 세지 않는다");
    assert_eq!(t.charge(plain), 28_000);
    assert_eq!(
        (t.charge(refunded), t.charge(edited), t.charge(added), t.charge(cancelled)),
        (22_700, 15_000, 33_000, 12_000)
    );
    assert_eq!((t.count("billing_adjustment"), t.count("billing_adjustment_fund")), kept);
    assert_ne!(t.state(), "FRESH", "실제 금액이 바뀌었으니 재정산");
    t.generate();
    assert_eq!(t.state(), "FRESH");
    // 재원 지정 환불도 그대로: 이용권 10,000 − 300
    let s = t.db.read(|c| repo::settle::summary(c, t.ws, &t.items)).unwrap().unwrap();
    assert_eq!(s.total.voucher, 9_700);
}

/// 방법만 가져와 지금 기간으로 다시 센다. 지금 금액은 그대로이고 모호한 부서는 잇지 않는다.
#[test]
fn 이전_작업공간의_방법만_가져와_지금_기간으로_다시_센다() {
    let t = T::new();
    let s = setting(vec![rule(강사료, PerTwoSessions, 7_000), rule(재료비, PerClass, 5_500)], &[("화", 2)]);
    let prev = t.dept(t.ws, "로봇과학", "A", "화", vec![fee(강사료, 28_000)], s.clone());
    t.dept(t.ws, "로봇", "과학B", "화", vec![], s.clone());
    t.dept(t.ws, "수기", "", "화", vec![], FeeSetting::default());
    // 이름은 앞이지만 날짜는 뒤 — 차례는 날짜로 정한다
    let nov = t.workspace("가-11월", "2026-11-02", "2026-11-20"); // 화 3·10·17
    let a = t.dept(nov, "로봇과학", "A", "", vec![fee(강사료, 11_111)], FeeSetting::default());
    let b = t.dept(nov, "로봇과학", "B", "화", vec![], FeeSetting::default());
    let c_ = t.dept(nov, "수기", "", "화", vec![], FeeSetting::default());
    let n = t.dept(nov, "새부서", "", "화", vec![], FeeSetting::default());

    let p = t.db.read(|c| import_preview(c, nov, None)).unwrap();
    assert_eq!(p.source_id, Some(t.ws));
    let st = |id: i64| p.rows.iter().find(|r| r.department_id == id).unwrap().status.clone();
    assert_eq!(st(a), ImportStatus::Ready);
    assert_eq!(st(b), ImportStatus::Ambiguous, "이름표만 같고 나뉜 자리가 다르다");
    assert_eq!(st(c_), ImportStatus::SourceManual);
    assert_eq!(st(n), ImportStatus::NoMatch);
    assert!(t.db.write(|c| import(c, nov, t.ws, &[a, b])).is_err());
    assert!(t.db.read(|c| get(c, a)).unwrap().rules.is_empty(), "하나라도 안 되면 모두 그대로");

    assert_eq!(t.db.write(|c| import(c, nov, t.ws, &[a])).unwrap(), 1);
    let r = t.row(nov, a);
    assert_eq!((r.days.as_str(), r.classes, r.sessions), ("화", 3, 6));
    assert_eq!(r.items[0].calculated, Some(21_000), "28,000 을 복사하지 않고 다시 센다");
    assert_eq!(t.fees(a)[0], 11_111, "지금 금액은 확정 전까지 그대로");
    assert_eq!(t.db.read(|c| get(c, prev)).unwrap(), s, "이전 작업공간은 그대로");
    let p = t.db.read(|c| import_preview(c, nov, None)).unwrap();
    assert_eq!(p.rows.iter().find(|r| r.department_id == a).unwrap().status, ImportStatus::HasSetting);
    // 가장 앞 작업공간에는 가져올 곳이 없다
    assert_eq!(t.db.read(|c| import_preview(c, t.ws, None)).unwrap().source_id, None);
}

#[test]
fn 요일이_바뀐_부서는_이전에_없던_요일의_차시를_짐작하지_않는다() {
    let t = T::new();
    t.dept(t.ws, "미술", "", "화", vec![], setting(vec![rule(강사료, PerSession, 3_500)], &[("화", 2)]));
    let nov = t.workspace("11월", "2026-11-02", "2026-11-30");
    let d = t.dept(nov, "미술", "", "화,목", vec![], FeeSetting::default());
    t.db.write(|c| import(c, nov, t.ws, &[d])).unwrap();
    let r = t.row(nov, d);
    assert_eq!(r.days, "화,목", "지금 요일을 덮어쓰지 않는다");
    assert!(r.problem.unwrap().contains("목요일"));
}

/// 작업공간 복사에 방법이 함께 오고, 금액은 기존 정책대로 기준금액 그대로 온다.
#[test]
fn 작업공간을_복사하면_계산_방법이_함께_온다() {
    let t = T::new();
    let s = setting(vec![rule(강사료, PerTwoSessions, 7_000)], &[("화", 2)]);
    t.dept(t.ws, "로봇과학", "A", "화", vec![fee(강사료, 28_000)], s.clone());
    let nov = t.workspace("11월", "2026-11-02", "2026-11-20");
    t.db.write(|c| {
        repo::workspace_copy::run(
            c,
            nov,
            &WorkspaceCopyInput { source_workspace_id: t.ws, departments: true, enrollments: false },
            &t.items,
        )
    })
    .unwrap();
    let r = t.db.read(|c| preview(c, nov)).unwrap().rows.remove(0);
    assert_eq!(t.db.read(|c| get(c, r.department_id)).unwrap(), s);
    assert_eq!((r.current_total, r.new_total, r.changed), (28_000, 21_000, true), "재계산 필요로 보인다");
}

#[test]
fn 잘못된_설정은_부서까지_함께_되돌린다() {
    let t = T::new();
    let bad = setting(vec![rule(강사료, PerSession, 0)], &[("화", 1)]);
    let r = t.db.write(|c| save_department(c, t.ws, None, &input("새부서", "", "화", vec![]), Some(&bad)));
    assert!(r.is_err());
    assert_eq!(t.count("department"), 0);
}
