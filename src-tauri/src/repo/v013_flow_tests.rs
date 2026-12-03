//! v0.1.13 보완 — 취소와 무관한 환불·조정 · 일괄 정산 시험. 학생은 모두 가명이다.

use crate::db::Db;
use crate::domain::Program;
use crate::model::{
    CostItem, DepartmentInput, EligibilityInput, EnrollmentInput, Fee, StudentInput, WorkspaceInput,
};
use crate::repo;
use crate::repo::refund_adjust::RefundAdjustInput;
use crate::repo::refund_fund::RefundFundInput;

const 강사료: &str = "INSTRUCTOR";

fn fee(code: &str, amount: i64) -> Fee {
    Fee {
        item_code: code.to_string(),
        amount,
    }
}

struct T {
    db: Db,
    year: i64,
    items: Vec<CostItem>,
}

impl T {
    /// 이용권 연간 10,000 · 자유수강권 0
    fn new() -> Self {
        Self::with(10_000, 0)
    }

    /// 이용권 · 자유수강권 연간 한도를 정해 만든다 (v0.1.14 시험)
    fn with(voucher: i64, free: i64) -> Self {
        let db = Db::open_memory().unwrap();
        let year = db
            .write(|c| repo::year::create_year(c, 2026, "2026학년도"))
            .unwrap();
        db.write(|c| {
            repo::policy::save(c, year, "VOUCHER", voucher, false, "", &[])?;
            repo::policy::save(c, year, "FREE_VOUCHER", free, false, "", &[])
        })
        .unwrap();
        let items = db.read(|c| repo::cost_items(c)).unwrap();
        Self { db, year, items }
    }

    fn ws(&self, name: &str, s: &str, e: &str) -> i64 {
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

    fn student(&self, no: i64, name: &str, voucher: bool) -> i64 {
        self.db
            .write(|c| {
                let s = repo::student::create(
                    c,
                    self.year,
                    &StudentInput { grade: 3, class_no: "1".into(), student_no: no, name: name.into(), note: None },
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
                Ok(s)
            })
            .unwrap()
    }

    /// 강사료 `amount` 부서에 학생을 넣는다. 수강 id.
    fn enroll(&self, ws: i64, student: i64, amount: i64) -> i64 {
        self.db
            .write(|c| {
                let d = repo::department::create(
                    c,
                    ws,
                    &DepartmentInput {
                        name: format!("로봇과학{student}"),
                        class_name: Some("A".into()),
                        teacher: None,
                        days: None,
                        note: None,
                        fees: vec![fee(강사료, amount)],
                        capacity: None,
                        allowed_grades: Vec::new(),
                        custom_sessions: 0,
                    },
                )?;
                repo::enrollment::create(
                    c,
                    ws,
                    &EnrollmentInput { student_id: student, department_id: d, fees: Vec::new(), reason: None },
                    &self.items,
                )
            })
            .unwrap()
    }

    fn adjust(&self, e: i64, refund: i64, voucher: i64) -> crate::error::AppResult<i64> {
        self.db.write(|c| {
            repo::refund_adjust::create(
                c,
                &RefundAdjustInput {
                    enrollment_id: e,
                    refunds: vec![fee(강사료, refund)],
                    occurred_on: "2026-04-20".into(),
                    note: "휴강".into(),
                    funds: vec![RefundFundInput { item_code: 강사료.into(), voucher, free_voucher: 0 }],
                },
            )
        })
    }

    fn generate(&self, ws: i64) {
        self.db.write(|c| repo::settle::generate(c, ws)).unwrap();
    }

    fn state(&self, ws: i64) -> String {
        self.db.read(|c| repo::settle::status(c, ws)).unwrap().state
    }

    fn settlement_id(&self, ws: i64) -> Option<i64> {
        self.db.read(|c| repo::settle::latest_id(c, ws)).unwrap().map(|x| x.0)
    }

    /// (수익자, 이용권)
    fn funds(&self, ws: i64) -> (i64, i64) {
        let s = self.db.read(|c| repo::settle::summary(c, ws, &self.items)).unwrap().unwrap();
        (s.total.self_pay + s.total.voucher_over, s.total.voucher)
    }

    fn charge(&self, e: i64) -> i64 {
        self.db
            .read(|c| Ok(c.query_row("SELECT amount FROM charge WHERE enrollment_id = ?1 AND item_code = 'INSTRUCTOR'", [e], |r| r.get(0))?))
            .unwrap()
    }

    fn status_of(&self, e: i64) -> String {
        self.db
            .read(|c| Ok(c.query_row("SELECT status FROM enrollment WHERE id = ?1", [e], |r| r.get(0))?))
            .unwrap()
    }

    fn ledger_total(&self, st: i64) -> i64 {
        self.db
            .read(|c| repo::ledger::ledger(c, self.year, Program::Voucher, None))
            .unwrap()
            .rows
            .iter()
            .find(|r| r.student_id == st)
            .map(|r| r.total)
            .unwrap_or(0)
    }
}

// ─────────────────────────────────────────────── 취소와 무관한 환불 · 조정

/// ACTIVE 학생 휴강 환불 7,300 → 수익자 7,000 · 이용권 300. 수강은 취소되지 않는다.
#[test]
fn 휴강_환불은_수강을_취소하지_않고_재원까지_반영된다() {
    let t = T::new();
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명", true);
    let e = t.enroll(ws, st, 30_000);
    t.generate(ws);
    assert_eq!(t.funds(ws), (20_000, 10_000));

    // 창의 기준값 — 지금 재원별 배분
    let tg = t.db.read(|c| repo::refund_adjust::targets(c, ws, st)).unwrap();
    let it = tg.list[0].items.iter().find(|i| i.item_code == 강사료).unwrap();
    assert_eq!((tg.total_self_pay, tg.total_voucher, tg.total_free_voucher), (20_000, 10_000, 0));
    assert_eq!((it.charge, it.self_pay, it.voucher), (30_000, 20_000, 10_000));

    // 이용권 사용액보다 많은 지정은 아무것도 남기지 않는다(금액도 그대로)
    assert!(t.adjust(e, 7_300, 12_000).is_err());
    assert_eq!(t.charge(e), 30_000);
    assert_eq!(t.state(ws), "FRESH");

    let adj = t.adjust(e, 7_300, 300).unwrap();
    assert_eq!(t.status_of(e), "ACTIVE");
    assert_eq!(t.charge(e), 22_700);
    assert_ne!(t.state(ws), "FRESH");
    let src: String = t
        .db
        .read(|c| Ok(c.query_row("SELECT source FROM billing_adjustment WHERE id = ?1", [adj], |r| r.get(0))?))
        .unwrap();
    assert_eq!(src, "INDIVIDUAL", "기존 개별 조정 기록을 그대로 쓴다");

    t.generate(ws);
    assert_eq!(t.funds(ws), (13_000, 9_700));
    assert_eq!(t.ledger_total(st), 9_700);

    // 지우면 금액 원복 · 재원 지정 삭제 · 낡음 → 재정산하면 원래대로
    t.db.write(|c| repo::adjustment::delete_many(c, &[adj])).unwrap();
    assert_eq!(t.charge(e), 30_000);
    let left: i64 = t
        .db
        .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM billing_adjustment_fund", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(left, 0);
    assert_ne!(t.state(ws), "FRESH");
    t.generate(ws);
    assert_eq!(t.funds(ws), (20_000, 10_000));
    assert_eq!(t.ledger_total(st), 10_000);
}

#[test]
fn 환불_조정은_발생일_사유_금액을_검사한다() {
    let t = T::new();
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명", false);
    let e = t.enroll(ws, st, 30_000);
    let mk = |refund: i64, day: &str, note: &str| {
        t.db.write(|c| {
            repo::refund_adjust::create(
                c,
                &RefundAdjustInput {
                    enrollment_id: e,
                    refunds: vec![fee(강사료, refund)],
                    occurred_on: day.into(),
                    note: note.into(),
                    funds: Vec::new(),
                },
            )
        })
    };
    assert!(mk(7_300, "", "휴강").is_err(), "발생일 필수");
    assert!(mk(7_300, "2026-04-20", "  ").is_err(), "사유 필수");
    assert!(mk(40_000, "2026-04-20", "휴강").is_err(), "지금 금액보다 많은 환불");
    assert!(mk(0, "2026-04-20", "휴강").is_err(), "환불액 없음");
    // 지원금이 없는 학생은 수익자 환불만
    mk(7_300, "2026-04-20", "휴강").unwrap();
    t.generate(ws);
    assert_eq!(t.funds(ws), (22_700, 0));
}

// ─────────────────────────────────────────────── 일괄 정산

/// 3월 최신 · 4월 재정산 필요(재원 환불) · 5월 정산 없음 · 6월 최신.
/// 4월 → 5월을 고르면 기간 순으로 만들고, 앞 정산 때문에 낡은 6월도 함께 다시 만든다.
#[test]
fn 일괄_정산은_기간_순으로_만들고_돌려받은_지원금이_다음_작업공간에_쓰인다() {
    let t = T::new();
    // 일부러 이름 · 만든 순서를 섞는다 — 차례는 날짜로만 정해져야 한다
    let may = t.ws("가-5월", "2026-05-01", "2026-05-31");
    let jun = t.ws("나-6월", "2026-06-01", "2026-06-30");
    let mar = t.ws("다-3월", "2026-03-01", "2026-03-31");
    let apr = t.ws("라-4월", "2026-04-01", "2026-04-30");
    let kim = t.student(1, "김가명", true);
    let plain = t.student(2, "이가명", false);
    t.enroll(mar, plain, 20_000);
    let e = t.enroll(apr, kim, 30_000);
    t.enroll(may, kim, 30_000);
    t.enroll(jun, plain, 20_000);
    t.generate(mar);
    t.generate(apr);
    t.generate(jun);
    assert_eq!(t.funds(apr), (20_000, 10_000));
    t.adjust(e, 7_300, 300).unwrap();

    let tg = t.db.read(|c| repo::settle_bulk::targets(c, t.year, None)).unwrap();
    let names: Vec<(&str, &str)> = tg.iter().map(|x| (x.name.as_str(), x.state.as_str())).collect();
    assert_eq!(
        names,
        vec![("다-3월", "FRESH"), ("라-4월", "STALE_DATA"), ("가-5월", "NONE"), ("나-6월", "FRESH")]
    );
    let pick: Vec<i64> = tg.iter().filter(|x| x.state != "FRESH").map(|x| x.workspace_id).collect();
    let mar_sid = t.settlement_id(mar);

    let r = repo::settle_bulk::run(&t.db, t.year, &pick).unwrap();
    let got: Vec<(&str, &str)> = r.iter().map(|x| (x.name.as_str(), x.outcome.as_str())).collect();
    assert_eq!(got, vec![("라-4월", "DONE"), ("가-5월", "DONE"), ("나-6월", "CASCADE")]);
    for ws in [mar, apr, may, jun] {
        assert_eq!(t.state(ws), "FRESH");
    }
    assert_eq!(t.settlement_id(mar), mar_sid, "최신이던 3월은 건드리지 않는다");
    assert_eq!(t.funds(apr), (13_000, 9_700));
    assert_eq!(t.funds(may), (29_700, 300), "4월에서 돌려받은 이용권 300이 5월에 쓰인다");
    assert_eq!(t.ledger_total(kim), 10_000);

    // 다시 열면 모두 최신 — 고를 것이 없다
    let again = t.db.read(|c| repo::settle_bulk::targets(c, t.year, None)).unwrap();
    assert!(again.iter().all(|x| x.state == "FRESH"));
}

/// 3월 낡음 · 4월 없음 · 5월 실패(재원 지정이 맞지 않음) · 6월 없음.
/// 3·4월은 만들어 남기고 5월에서 멈추며 6월은 처리하지 않는다. 고치고 다시 하면 이어진다.
#[test]
fn 일괄_정산은_실패한_곳에서_멈추고_앞의_성공은_남긴다() {
    let t = T::new();
    let mar = t.ws("3월", "2026-03-01", "2026-03-31");
    let apr = t.ws("4월", "2026-04-01", "2026-04-30");
    let may = t.ws("5월", "2026-05-01", "2026-05-31");
    let jun = t.ws("6월", "2026-06-01", "2026-06-30");
    let plain = t.student(1, "이가명", false);
    let e_mar = t.enroll(mar, plain, 20_000);
    t.generate(mar);
    t.db
        .write(|c| repo::enrollment::update_fees(c, e_mar, &[fee(강사료, 18_000)], "수정", &t.items))
        .unwrap();
    t.enroll(apr, plain, 20_000);
    let e_may = t.enroll(may, plain, 20_000);
    t.enroll(jun, plain, 20_000);
    // 5월: 환불 기록에 있을 수 없는 이용권 몫을 억지로 넣는다 → 정산 실패
    let adj = t.adjust(e_may, 1_000, 0).unwrap();
    t.db
        .write(|c| {
            c.execute(
                "INSERT INTO billing_adjustment_fund (adjustment_id, item_code, fund, amount) VALUES (?1, 'INSTRUCTOR', 'VOUCHER', 500)",
                [adj],
            )?;
            Ok(())
        })
        .unwrap();

    let all = [mar, apr, may, jun];
    let r = repo::settle_bulk::run(&t.db, t.year, &all).unwrap();
    let got: Vec<(&str, &str)> = r.iter().map(|x| (x.name.as_str(), x.outcome.as_str())).collect();
    assert_eq!(got, vec![("3월", "DONE"), ("4월", "DONE"), ("5월", "FAILED"), ("6월", "NOT_RUN")]);
    assert!(!r[2].message.is_empty());
    assert_eq!((t.state(mar).as_str(), t.state(apr).as_str()), ("FRESH", "FRESH"));
    assert_eq!(t.state(may), "NONE");
    assert_eq!(t.state(jun), "NONE");

    // 고친 뒤 다시 — 상태를 새로 읽어 최신은 건너뛴다
    t.db
        .write(|c| {
            c.execute("DELETE FROM billing_adjustment_fund WHERE adjustment_id = ?1", [adj])?;
            Ok(())
        })
        .unwrap();
    let tg = t.db.read(|c| repo::settle_bulk::targets(c, t.year, Some(&all))).unwrap();
    let pick: Vec<i64> = tg.iter().filter(|x| x.state != "FRESH").map(|x| x.workspace_id).collect();
    assert_eq!(pick, vec![may, jun]);
    let r = repo::settle_bulk::run(&t.db, t.year, &pick).unwrap();
    assert!(r.iter().all(|x| x.outcome == "DONE"));
    for ws in all {
        assert_eq!(t.state(ws), "FRESH");
    }
}

// ─────────────────────────────────────────────── v0.1.14 — 재원 상한은 학생 전체

const 수용비: &str = "OPERATION";
const 재료비: &str = "MATERIAL";

impl T {
    /// 여러 항목 부서에 학생을 넣는다. 수강 id.
    fn enroll_fees(&self, ws: i64, student: i64, name: &str, fees: Vec<Fee>) -> i64 {
        self.db
            .write(|c| {
                let d = repo::department::create(
                    c,
                    ws,
                    &DepartmentInput {
                        name: name.into(),
                        class_name: Some("A".into()),
                        teacher: None,
                        days: None,
                        note: None,
                        fees,
                        capacity: None,
                        allowed_grades: Vec::new(),
                        custom_sessions: 0,
                    },
                )?;
                repo::enrollment::create(
                    c,
                    ws,
                    &EnrollmentInput { student_id: student, department_id: d, fees: Vec::new(), reason: None },
                    &self.items,
                )
            })
            .unwrap()
    }

    /// 환불·조정 — (항목, 환불액, 이용권 몫, 자유수강권 몫)
    fn adjust_items(&self, e: i64, rows: &[(&str, i64, i64, i64)]) -> crate::error::AppResult<i64> {
        self.db.write(|c| {
            repo::refund_adjust::create(
                c,
                &RefundAdjustInput {
                    enrollment_id: e,
                    refunds: rows.iter().map(|(i, r, _, _)| fee(i, *r)).collect(),
                    occurred_on: "2026-04-20".into(),
                    note: "휴강".into(),
                    funds: rows
                        .iter()
                        .map(|(i, _, v, f)| RefundFundInput { item_code: (*i).into(), voucher: *v, free_voucher: *f })
                        .collect(),
                },
            )
        })
    }

    /// (수익자, 이용권, 자유수강권) 학생 전체
    fn funds3(&self, ws: i64) -> (i64, i64, i64) {
        let s = self.db.read(|c| repo::settle::summary(c, ws, &self.items)).unwrap().unwrap();
        (s.total.self_pay + s.total.voucher_over, s.total.voucher, s.total.free_voucher)
    }

    /// 칸 (수강, 항목) 의 (수익자, 이용권, 자유수강권)
    fn cell(&self, ws: i64, e: i64, item: &str) -> (i64, i64, i64) {
        self.db
            .read(|c| {
                Ok(c.query_row(
                    "SELECT COALESCE(SUM(CASE WHEN a.fund IN ('SELF_PAY','VOUCHER_OVER') THEN a.amount END),0),
                            COALESCE(SUM(CASE WHEN a.fund = 'VOUCHER' THEN a.amount END),0),
                            COALESCE(SUM(CASE WHEN a.fund = 'FREE_VOUCHER' THEN a.amount END),0)
                       FROM settlement_alloc a JOIN settlement s ON s.id = a.settlement_id AND s.is_latest = 1
                      WHERE s.workspace_id = ?1 AND a.enrollment_id = ?2 AND a.item_code = ?3",
                    rusqlite::params![ws, e, item],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?)
            })
            .unwrap()
    }
}

/// A. 실사용 재현 — 로봇과학(강사료 28,000 · 수용비 1,500)은 전액 이용권, 수익자 부담은 다른
/// 부서(미술 20,000)에만 있다. 강사료 7,000 → 수익자, 수용비 300 → 이용권으로 저장되어야 하고,
/// 재정산하면 학생 전체 수익자 −7,000 · 이용권 −300 이다. 지우면 원래대로. (F 포함)
#[test]
fn 항목에_수익자_배분이_없어도_학생_전체_수익자_부담이_있으면_수익자로_환불한다() {
    let t = T::with(29_500, 0);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명", true);
    let robot = t.enroll_fees(ws, st, "로봇과학", vec![fee(강사료, 28_000), fee(수용비, 1_500)]);
    let art = t.enroll_fees(ws, st, "미술", vec![fee(재료비, 20_000)]);
    t.generate(ws);
    assert_eq!(t.funds3(ws), (20_000, 29_500, 0));
    assert_eq!(t.cell(ws, robot, 강사료), (0, 28_000, 0), "실사용과 같은 모양 — 강사료 수익자 0");
    assert_eq!(t.cell(ws, robot, 수용비), (0, 1_500, 0));

    let tg = t.db.read(|c| repo::refund_adjust::targets(c, ws, st)).unwrap();
    assert_eq!((tg.total_self_pay, tg.total_voucher), (20_000, 29_500), "상한은 학생 전체");

    let adj = t.adjust_items(robot, &[(강사료, 7_000, 0, 0), (수용비, 300, 300, 0)]).unwrap();
    assert_eq!(t.status_of(robot), "ACTIVE");
    assert_ne!(t.state(ws), "FRESH");
    t.generate(ws);
    assert_eq!(t.funds3(ws), (13_000, 29_200, 0), "수익자 −7,000 · 이용권 −300");
    // 칸마다 합 = 지금 charge (정산이 verify 를 통과했다) · 맞바꿈은 미술 칸에서
    assert_eq!(t.cell(ws, robot, 강사료), (0, 21_000, 0));
    assert_eq!(t.cell(ws, robot, 수용비), (0, 1_200, 0));
    assert_eq!(t.cell(ws, art, 재료비), (13_000, 7_000, 0));
    assert_eq!(t.ledger_total(st), 29_200, "사용 대장도 300 감소");

    // [재원] 창도 같은 기록을 같은 규칙으로 보여 준다 — 상한은 학생 전체
    let v = t.db.read(|c| repo::refund_fund::view(c, adj)).unwrap();
    assert_eq!((v.cap_self_pay, v.cap_voucher, v.cap_free_voucher), (20_000, 29_500, 0));
    let mut sums = (0, 0);
    for i in &v.items {
        sums.0 += i.self_pay;
        sums.1 += i.voucher;
    }
    assert_eq!(sums, (7_000, 300));
    // 같은 지정을 [재원] 경로로 다시 저장해도 된다
    t.db
        .write(|c| {
            repo::refund_fund::save(
                c,
                adj,
                &[
                    RefundFundInput { item_code: 강사료.into(), voucher: 0, free_voucher: 0 },
                    RefundFundInput { item_code: 수용비.into(), voucher: 300, free_voucher: 0 },
                ],
            )
        })
        .unwrap();

    // F. 지우면 금액 · 재원 지정 원복 → 재정산하면 처음 배분
    t.db.write(|c| repo::adjustment::delete_many(c, &[adj])).unwrap();
    assert_ne!(t.state(ws), "FRESH");
    t.generate(ws);
    assert_eq!(t.funds3(ws), (20_000, 29_500, 0));
    assert_eq!(t.cell(ws, robot, 강사료), (0, 28_000, 0));
    assert_eq!(t.cell(ws, art, 재료비), (20_000, 0, 0));
}

/// B. 학생 전체 수익자 5,000 인데 수익자 환불 7,000 → 거절, 아무것도 바뀌지 않는다.
#[test]
fn 학생_전체_수익자_부담보다_많이_환불하면_거절한다() {
    let t = T::new(); // 이용권 10,000
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명", true);
    let e = t.enroll_fees(ws, st, "로봇과학", vec![fee(강사료, 15_000)]);
    t.generate(ws);
    assert_eq!(t.funds3(ws), (5_000, 10_000, 0));
    let err = t.adjust_items(e, &[(강사료, 7_000, 0, 0)]).unwrap_err();
    assert!(err.message.contains("수익자 부담금은 환불 전 전체 사용액 5,000원까지"), "{}", err.message);
    assert_eq!(t.charge(e), 15_000, "금액도 그대로");
    assert_eq!(t.state(ws), "FRESH");
    // 수익자 5,000 + 이용권 2,000 이면 된다
    t.adjust_items(e, &[(강사료, 7_000, 2_000, 0)]).unwrap();
    t.generate(ws);
    assert_eq!(t.funds3(ws), (0, 8_000, 0));
}

/// C. 학생 전체 이용권 10,000 인데 여러 항목 합 10,001 → 거절. 딱 10,000 은 된다.
#[test]
fn 여러_항목_이용권_환불_합이_학생_전체_이용권을_넘으면_거절한다() {
    let t = T::new();
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명", true);
    let e = t.enroll_fees(ws, st, "로봇과학", vec![fee(강사료, 8_000), fee(수용비, 7_000)]);
    t.generate(ws);
    assert_eq!(t.funds3(ws), (5_000, 10_000, 0));
    let err = t
        .adjust_items(e, &[(강사료, 6_000, 6_000, 0), (수용비, 5_000, 4_001, 0)])
        .unwrap_err();
    assert!(err.message.contains("방과후 이용권은 환불 전 전체 사용액 10,000원까지"), "{}", err.message);
    assert_eq!(t.charge(e), 8_000);
    t.adjust_items(e, &[(강사료, 6_000, 6_000, 0), (수용비, 5_000, 4_000, 0)])
        .unwrap();
    t.generate(ws);
    assert_eq!(t.funds3(ws), (4_000, 0, 0));
}

/// D. 자유수강권도 학생 전체 실제 사용액이 상한이다.
#[test]
fn 자유수강권_환불은_학생_전체_자유수강권_사용액까지다() {
    let t = T::with(0, 15_000);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명", false);
    t.db
        .write(|c| {
            repo::eligibility::create(
                c,
                t.year,
                &EligibilityInput {
                    student_id: st,
                    program: "FREE_VOUCHER".into(),
                    valid_from: None,
                    valid_to: None,
                    note: None,
                },
            )
        })
        .unwrap();
    let e = t.enroll_fees(ws, st, "로봇과학", vec![fee(강사료, 30_000)]);
    t.generate(ws);
    assert_eq!(t.funds3(ws), (15_000, 0, 15_000));
    let err = t.adjust_items(e, &[(강사료, 20_000, 0, 15_001)]).unwrap_err();
    assert!(err.message.contains("자유수강권은 환불 전 전체 사용액 15,000원까지"), "{}", err.message);
    t.adjust_items(e, &[(강사료, 20_000, 0, 15_000)]).unwrap();
    t.generate(ws);
    assert_eq!(t.funds3(ws), (10_000, 0, 0));
}

/// E. 기본값 — 지원금 몫을 정하지 않으면(0) 수익자 우선, 예전과 같다.
#[test]
fn 지원금_몫을_정하지_않으면_수익자에서_환불한다() {
    let t = T::with(29_500, 0);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명", true);
    let robot = t.enroll_fees(ws, st, "로봇과학", vec![fee(강사료, 28_000), fee(수용비, 1_500)]);
    t.enroll_fees(ws, st, "미술", vec![fee(재료비, 20_000)]);
    t.adjust_items(robot, &[(강사료, 7_000, 0, 0), (수용비, 300, 0, 0)]).unwrap();
    t.generate(ws);
    assert_eq!(t.funds3(ws), (12_700, 29_500, 0));
}

// ─────────────────────────────────────────────── 자유수강권 분할 (이용권과 같은 학생 전체 기준)

impl T {
    fn free_elig(&self, st: i64) {
        self.db
            .write(|c| {
                repo::eligibility::create(
                    c,
                    self.year,
                    &EligibilityInput {
                        student_id: st,
                        program: "FREE_VOUCHER".into(),
                        valid_from: None,
                        valid_to: None,
                        note: None,
                    },
                )
            })
            .unwrap();
    }

    /// 자유수강권 사용 대장 (누적, 잔액)
    fn free_ledger(&self, st: i64) -> (i64, Option<i64>) {
        let l = self
            .db
            .read(|c| repo::ledger::ledger(c, self.year, Program::FreeVoucher, None))
            .unwrap();
        let r = l.rows.iter().find(|r| r.student_id == st).unwrap();
        (r.total, r.remaining)
    }
}

/// 자유수강권 대상자(한도 20,000) — 로봇과학 강사료 28,000 · 수용비 1,500, 미술 재료비 20,000.
/// 환불 전: 자유수강권은 강사료에 20,000, 나머지 29,500 은 수익자.
/// ① 강사료 10,000 환불 → 수익자 7,000 + 자유수강권 3,000
/// ② 수용비(자유수강권 배분 0원) 1,000 환불 → 자유수강권 1,000 (다른 칸과 맞바꿈)
#[test]
fn 자유수강권_대상자도_수익자와_자유수강권으로_나눠_환불한다() {
    let t = T::with(0, 20_000);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "이가명", false);
    t.free_elig(st);
    let robot = t.enroll_fees(ws, st, "로봇과학", vec![fee(강사료, 28_000), fee(수용비, 1_500)]);
    let art = t.enroll_fees(ws, st, "미술", vec![fee(재료비, 20_000)]);
    t.generate(ws);
    assert_eq!(t.funds3(ws), (29_500, 0, 20_000));
    assert_eq!(t.cell(ws, robot, 강사료), (8_000, 0, 20_000));
    assert_eq!(t.cell(ws, robot, 수용비), (1_500, 0, 0), "수용비 칸 자유수강권 0원");
    assert_eq!(t.free_ledger(st), (20_000, Some(0)));

    let tg = t.db.read(|c| repo::refund_adjust::targets(c, ws, st)).unwrap();
    assert_eq!((tg.total_self_pay, tg.total_voucher, tg.total_free_voucher), (29_500, 0, 20_000));

    // 상한은 지원 한도가 아니라 학생 전체 실제 자유수강권 사용액(20,000): 20,000 + 1,000 → 거절
    let err = t
        .adjust_items(robot, &[(강사료, 20_000, 0, 20_000), (수용비, 1_000, 0, 1_000)])
        .unwrap_err();
    assert!(err.message.contains("자유수강권은 환불 전 전체 사용액 20,000원까지"), "{}", err.message);

    let adj = t
        .adjust_items(robot, &[(강사료, 10_000, 0, 3_000), (수용비, 1_000, 0, 1_000)])
        .unwrap();
    assert_eq!(t.status_of(robot), "ACTIVE");
    assert_ne!(t.state(ws), "FRESH");
    t.generate(ws);
    // 학생 전체: 수익자 −7,000 · 자유수강권 −4,000 (3,000 + 1,000)
    assert_eq!(t.funds3(ws), (22_500, 0, 16_000));
    // 칸마다 합 = 지금 charge (강사료 18,000 · 수용비 500 · 재료비 20,000)
    assert_eq!(t.cell(ws, robot, 강사료), (2_000, 0, 16_000));
    assert_eq!(t.cell(ws, robot, 수용비), (500, 0, 0));
    assert_eq!(t.cell(ws, art, 재료비), (20_000, 0, 0));
    // 자유수강권 사용 대장 · 잔액
    assert_eq!(t.free_ledger(st), (16_000, Some(4_000)));

    // [재원] 창도 같은 상한을 보여 준다
    let v = t.db.read(|c| repo::refund_fund::view(c, adj)).unwrap();
    assert_eq!((v.cap_self_pay, v.cap_free_voucher), (29_500, 20_000));

    // 지우면 금액 · 재원 지정 원복 → 재정산하면 처음 배분
    t.db.write(|c| repo::adjustment::delete_many(c, &[adj])).unwrap();
    assert_ne!(t.state(ws), "FRESH");
    t.generate(ws);
    assert_eq!(t.funds3(ws), (29_500, 0, 20_000));
    assert_eq!(t.cell(ws, robot, 강사료), (8_000, 0, 20_000));
    assert_eq!(t.free_ledger(st), (20_000, Some(0)));
}

/// 수강 취소 환불 기록에서 [재원]으로 수익자 7,000 + 자유수강권 3,000.
#[test]
fn 자유수강권_대상자의_취소_환불도_재원을_나눠_지정한다() {
    let t = T::with(0, 20_000);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "이가명", false);
    t.free_elig(st);
    let e = t.enroll_fees(ws, st, "로봇과학", vec![fee(강사료, 30_000)]);
    t.generate(ws);
    assert_eq!(t.funds3(ws), (10_000, 0, 20_000));
    let adj = t
        .db
        .write(|c| {
            let before = repo::enrollment::get(c, e, &t.items)?;
            repo::enrollment::cancel(c, e, Some(&[fee(강사료, 20_000)]), "중도 취소", &t.items)?;
            repo::adjustment::create_refund(
                c,
                e,
                &before,
                &crate::model::AdjustmentInput { occurred_on: Some("2026-04-25".into()), note: Some("취소".into()) },
                &t.items,
            )
        })
        .unwrap();
    t.db
        .write(|c| {
            repo::refund_fund::save(c, adj, &[RefundFundInput { item_code: 강사료.into(), voucher: 0, free_voucher: 3_000 }])
        })
        .unwrap();
    t.generate(ws);
    assert_eq!(t.funds3(ws), (3_000, 0, 17_000));
    assert_eq!(t.free_ledger(st), (17_000, Some(3_000)));
}
