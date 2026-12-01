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
        let db = Db::open_memory().unwrap();
        let year = db
            .write(|c| repo::year::create_year(c, 2026, "2026학년도"))
            .unwrap();
        db.write(|c| {
            repo::policy::save(c, year, "VOUCHER", 10_000, false, "", &[])?;
            repo::policy::save(c, year, "FREE_VOUCHER", 0, false, "", &[])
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
    let it = tg[0].items.iter().find(|i| i.item_code == 강사료).unwrap();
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
