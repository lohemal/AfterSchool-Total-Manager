//! 재원별 환불 · 무제한 통합 시험 (v0.1.13).
//!
//! 실제 스키마 위에서 '환불 기록 → 재원 지정 → 재정산 → 배분'이 이어지는지 본다.
//! 엔진의 경계값은 `domain/settle_tests.rs` 에서 본다.

use crate::db::Db;
use crate::domain::Program;
use crate::model::{
    AdjustmentInput, CostItem, DeltaRegister, DepartmentInput, EligibilityInput, EnrollmentInput,
    Fee, GrantInput, StudentInput, WorkspaceInput,
};
use crate::repo;
use crate::repo::refund_fund::RefundFundInput;

const 강사료: &str = "INSTRUCTOR";
const 수용비: &str = "OPERATION";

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
    fn new() -> Self {
        let db = Db::open_memory().unwrap();
        let year = db
            .write(|c| repo::year::create_year(c, 2026, "2026학년도"))
            .unwrap();
        let items = db.read(|c| repo::cost_items(c)).unwrap();
        Self { db, year, items }
    }

    fn policy(&self, voucher: i64, free: i64) {
        self.db
            .write(|c| {
                repo::policy::save(c, self.year, "VOUCHER", voucher, false, "", &[])?;
                repo::policy::save(c, self.year, "FREE_VOUCHER", free, false, "", &[])
            })
            .unwrap();
    }

    fn ws(&self, name: &str, start: &str, end: &str) -> i64 {
        self.db
            .write(|c| {
                repo::year::create_workspace(
                    c,
                    self.year,
                    &WorkspaceInput {
                        name: name.into(),
                        start_date: start.into(),
                        end_date: end.into(),
                        note: None,
                    },
                )
            })
            .unwrap()
    }

    fn student(&self, no: i64, name: &str) -> i64 {
        self.db
            .write(|c| {
                repo::student::create(
                    c,
                    self.year,
                    &StudentInput {
                        grade: 3,
                        class_no: "1".into(),
                        student_no: no,
                        name: name.into(),
                        note: None,
                    },
                )
            })
            .unwrap()
    }

    fn elig(&self, student: i64, program: Program) {
        self.db
            .write(|c| {
                repo::eligibility::create(
                    c,
                    self.year,
                    &EligibilityInput {
                        student_id: student,
                        program: program.code().into(),
                        valid_from: None,
                        valid_to: None,
                        note: None,
                    },
                )
            })
            .unwrap();
    }

    fn dept(&self, ws: i64, name: &str, fees: Vec<Fee>) -> i64 {
        self.db
            .write(|c| {
                repo::department::create(
                    c,
                    ws,
                    &DepartmentInput {
                        name: name.into(),
                        class_name: Some("A반".into()),
                        teacher: None,
                        days: None,
                        note: None,
                        fees,
                        capacity: None,
                        allowed_grades: Vec::new(),
                        custom_sessions: 0,
                    },
                )
            })
            .unwrap()
    }

    fn enroll(&self, ws: i64, student: i64, dept: i64) -> i64 {
        self.db
            .write(|c| {
                repo::enrollment::create(
                    c,
                    ws,
                    &EnrollmentInput {
                        student_id: student,
                        department_id: dept,
                        fees: Vec::new(),
                        reason: None,
                    },
                    &self.items,
                )
            })
            .unwrap()
    }

    /// 개별 차액 환불 — 금액을 고치고 환불 기록을 남긴다. 기록 id.
    fn refund_individual(&self, e: i64, fees: Vec<Fee>) -> i64 {
        self.db
            .write(|c| {
                repo::adjustment::update_fees_with_delta(
                    c,
                    e,
                    &fees,
                    "환불",
                    &DeltaRegister {
                        register: true,
                        occurred_on: Some("2026-04-15".into()),
                        note: Some("중도 환불".into()),
                    },
                    &self.items,
                )
            })
            .unwrap()
            .into_iter()
            .next()
            .expect("환불 기록이 생겨야 한다")
    }

    /// 수강 취소 환불. 기록 id.
    fn refund_cancel(&self, e: i64, fees: Vec<Fee>) -> i64 {
        self.db
            .write(|c| {
                let before = repo::enrollment::get(c, e, &self.items)?;
                repo::enrollment::cancel(c, e, Some(&fees), "취소", &self.items)?;
                repo::adjustment::create_refund(
                    c,
                    e,
                    &before,
                    &AdjustmentInput {
                        occurred_on: Some("2026-04-15".into()),
                        note: Some("취소 환불".into()),
                    },
                    &self.items,
                )
            })
            .unwrap()
    }

    fn split(&self, adj: i64, rows: &[(&str, i64, i64)]) -> crate::error::AppResult<()> {
        let input: Vec<RefundFundInput> = rows
            .iter()
            .map(|(code, v, f)| RefundFundInput {
                item_code: code.to_string(),
                voucher: *v,
                free_voucher: *f,
            })
            .collect();
        self.db
            .write(|c| repo::refund_fund::save(c, adj, &input))
            .map(|_| ())
    }

    fn generate(&self, ws: i64) {
        self.db.write(|c| repo::settle::generate(c, ws)).unwrap();
    }

    fn state(&self, ws: i64) -> String {
        self.db.read(|c| repo::settle::status(c, ws)).unwrap().state
    }

    /// (수익자, 이용권, 자유수강권) — 수익자는 SELF_PAY + VOUCHER_OVER
    fn funds(&self, ws: i64) -> (i64, i64, i64) {
        let s = self
            .db
            .read(|c| repo::settle::summary(c, ws, &self.items))
            .unwrap()
            .expect("정산이 없습니다");
        (
            s.total.self_pay + s.total.voucher_over,
            s.total.voucher,
            s.total.free_voucher,
        )
    }
}

/// 사례 A — 개별 환불 7,300을 방과후드림처럼 수익자 7,000 · 이용권 300 으로.
#[test]
fn 사례A_재원_지정이_재정산_배분에_반영되고_삭제하면_원복된다() {
    let t = T::new();
    t.policy(10_000, 0);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명");
    t.elig(st, Program::Voucher);
    let d = t.dept(ws, "로봇과학", vec![fee(강사료, 30_000)]);
    let e = t.enroll(ws, st, d);
    t.generate(ws);
    assert_eq!(t.funds(ws), (20_000, 10_000, 0));

    let adj = t.refund_individual(e, vec![fee(강사료, 22_700)]);
    t.generate(ws);
    assert_eq!(t.funds(ws), (12_700, 10_000, 0), "기본값은 수익자 우선");

    // 재원 지정 창의 기준값
    let v = t.db.read(|c| repo::refund_fund::view(c, adj)).unwrap();
    let it = v.items.iter().find(|i| i.item_code == 강사료).unwrap();
    assert_eq!((it.refund, it.pre_self_pay, it.pre_voucher), (7_300, 20_000, 10_000));
    assert_eq!((it.self_pay, it.voucher), (7_300, 0));

    t.split(adj, &[(강사료, 300, 0)]).unwrap();
    assert_ne!(t.state(ws), "FRESH", "재원 지정은 정산을 낡음으로 만든다");
    t.generate(ws);
    assert_eq!(t.state(ws), "FRESH");
    assert_eq!(t.funds(ws), (13_000, 9_700, 0));
    let b = t
        .db
        .read(|c| repo::settle::program_rows(c, ws, Program::Voucher, &t.items))
        .unwrap();
    assert_eq!(b[0].budget.as_ref().unwrap().used_now, 9_700);

    // 기본값으로 되돌리기(지원금 몫 0) → 다시 수익자 우선
    t.split(adj, &[(강사료, 0, 0)]).unwrap();
    t.generate(ws);
    assert_eq!(t.funds(ws), (12_700, 10_000, 0));

    // 다시 지정한 뒤 기록 삭제 → charge 원복 + 재원 지정도 사라짐
    t.split(adj, &[(강사료, 300, 0)]).unwrap();
    t.generate(ws);
    t.db.write(|c| repo::adjustment::delete_many(c, &[adj])).unwrap();
    assert_ne!(t.state(ws), "FRESH");
    let left: i64 = t
        .db
        .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM billing_adjustment_fund", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(left, 0);
    t.generate(ws);
    assert_eq!(t.funds(ws), (20_000, 10_000, 0));
}

#[test]
fn 합계_불일치와_재원_초과는_저장하지_않는다() {
    let t = T::new();
    t.policy(10_000, 0);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명");
    t.elig(st, Program::Voucher);
    let d = t.dept(ws, "로봇과학", vec![fee(강사료, 30_000)]);
    let e = t.enroll(ws, st, d);
    let adj = t.refund_individual(e, vec![fee(강사료, 10_000)]); // 환불 20,000
    t.generate(ws);
    let before = t.db.read(|c| Ok(c.query_row("SELECT data_version FROM workspace WHERE id = ?1", [ws], |r| r.get::<_, i64>(0))?)).unwrap();

    assert!(t.split(adj, &[(강사료, 12_000, 0)]).is_err(), "이용권 10,000 초과");
    assert!(t.split(adj, &[(강사료, 0, 1_000)]).is_err(), "자유수강권 사용 없음");
    assert!(t.split(adj, &[(강사료, 15_000, 6_000)]).is_err(), "총 환불액 초과");
    assert!(t.split(adj, &[(강사료, -1, 0)]).is_err(), "음수");
    assert!(t.split(adj, &[(수용비, 100, 0)]).is_err(), "환불 없는 항목");
    let after = t.db.read(|c| Ok(c.query_row("SELECT data_version FROM workspace WHERE id = ?1", [ws], |r| r.get::<_, i64>(0))?)).unwrap();
    assert_eq!(before, after, "거절된 저장은 아무것도 바꾸지 않는다");
    assert_eq!(t.state(ws), "FRESH");

    // 수익자 몫이 환불 전 수익자(20,000)를 넘지 않는 한 저장된다
    t.split(adj, &[(강사료, 10_000, 0)]).unwrap();
    t.generate(ws);
    assert_eq!(t.funds(ws), (10_000, 0, 0));
}

/// 자유수강권 포함 혼합 + 취소 환불 + 일반 학생 회귀.
#[test]
fn 취소_환불의_자유수강권_혼합과_일반학생_회귀() {
    let t = T::new();
    t.policy(10_000, 15_000);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let a = t.student(1, "가명일");
    t.elig(a, Program::Voucher);
    t.elig(a, Program::FreeVoucher);
    let plain = t.student(2, "가명이");
    let d = t.dept(ws, "미술", vec![fee(강사료, 30_000)]);
    let ea = t.enroll(ws, a, d);
    let ep = t.enroll(ws, plain, d);
    t.generate(ws);
    assert_eq!(t.funds(ws), (5_000 + 30_000, 10_000, 15_000));

    let adj = t.refund_cancel(ea, vec![fee(강사료, 22_000)]);
    let adj_plain = t.refund_cancel(ep, vec![fee(강사료, 22_700)]);
    t.split(adj, &[(강사료, 2_000, 3_000)]).unwrap();
    t.generate(ws);
    // 가명일: 수익 2,000 / 이용권 8,000 / 자유 12,000, 가명이: 수익 22,700
    assert_eq!(t.funds(ws), (2_000 + 22_700, 8_000, 12_000));

    // 일반 학생의 환불 기록은 재원을 지정하지 않아도 그대로다
    let v = t.db.read(|c| repo::refund_fund::view(c, adj_plain)).unwrap();
    assert!(!v.customized);
    assert_eq!(v.items[0].self_pay, 7_300);

    // 취소 환불 기록을 지우면(금액은 그대로) 재원 지정만 사라져 기본값으로
    t.db.write(|c| repo::adjustment::delete_many(c, &[adj])).unwrap();
    t.generate(ws);
    // 기본: 22,000 에서 이용권 10,000 · 자유 12,000 · 수익 0
    assert_eq!(t.funds(ws), (22_700, 10_000, 12_000));
}

/// 여러 항목 + 부서 일괄 환불 기록에도 같은 모델이 쓰인다.
#[test]
fn 부서_일괄_환불의_여러_항목_재원_지정() {
    let t = T::new();
    t.policy(10_000, 0);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명");
    t.elig(st, Program::Voucher);
    let d = t.dept(ws, "로봇과학", vec![fee(강사료, 25_000), fee(수용비, 5_000)]);
    t.enroll(ws, st, d);
    t.generate(ws);
    // 부서 기준금액을 내리고 일괄 반영 → 학생마다 환불 기록
    t.db
        .write(|c| {
            c.execute("UPDATE department_fee SET amount = 20000 WHERE department_id = ?1 AND item_code = ?2", rusqlite::params![d, 강사료])?;
            c.execute("UPDATE department_fee SET amount = 2700 WHERE department_id = ?1 AND item_code = ?2", rusqlite::params![d, 수용비])?;
            let diffs = repo::enrollment::fee_diff(c, ws, Some(d), &t.items)?;
            let picks: Vec<crate::model::FeePick> = diffs
                .iter()
                .map(|x| crate::model::FeePick {
                    enrollment_id: x.enrollment_id,
                    item_code: x.item_code.clone(),
                })
                .collect();
            repo::adjustment::create_batch(
                c,
                ws,
                d,
                &picks,
                &DeltaRegister {
                    register: true,
                    occurred_on: Some("2026-04-20".into()),
                    note: Some("강사 결강".into()),
                },
                &t.items,
            )
        })
        .unwrap();
    let adj: i64 = t
        .db
        .read(|c| Ok(c.query_row("SELECT id FROM billing_adjustment WHERE kind = 'REFUND'", [], |r| r.get(0))?))
        .unwrap();
    t.split(adj, &[(강사료, 300, 0), (수용비, 0, 0)]).unwrap();
    t.generate(ws);
    assert_eq!(t.funds(ws), (13_000, 9_700, 0));
    let v = t.db.read(|c| repo::refund_fund::view(c, adj)).unwrap();
    let total: i64 = v.items.iter().map(|i| i.refund).sum();
    let by_fund: i64 = v.items.iter().map(|i| i.self_pay + i.voucher + i.free_voucher).sum();
    assert_eq!((total, by_fund), (7_300, 7_300));
}

/// 무제한 자유수강권 — 한도 없이 전액 지원, 스냅샷에 큰 숫자가 남지 않는다.
#[test]
fn 무제한_자유수강권은_전액_지원되고_무제한으로_기록된다() {
    let t = T::new();
    t.policy(0, 50_000);
    let st = t.student(1, "이가명");
    t.elig(st, Program::FreeVoucher);
    t.db
        .write(|c| {
            repo::policy::grant_save(
                c,
                t.year,
                &GrantInput {
                    student_id: st,
                    program: "FREE_VOUCHER".into(),
                    period_id: None,
                    amount: 0,
                    reason: Some("시험".into()),
                    unlimited: true,
                },
            )
        })
        .unwrap();
    let mut total = 0;
    for (name, s, e, amount) in [
        ("3월", "2026-03-01", "2026-03-31", 80_000),
        ("4월", "2026-04-01", "2026-04-30", 70_000),
        ("5월", "2026-05-01", "2026-05-31", 90_000),
    ] {
        let ws = t.ws(name, s, e);
        let d = t.dept(ws, "로봇과학", vec![fee(강사료, amount)]);
        t.enroll(ws, st, d);
        t.generate(ws);
        assert_eq!(t.funds(ws), (0, 0, amount));
        let b = t
            .db
            .read(|c| repo::settle::program_rows(c, ws, Program::FreeVoucher, &t.items))
            .unwrap()[0]
            .budget
            .clone()
            .unwrap();
        assert!(b.unlimited);
        assert_eq!(b.available, amount, "엔진용 큰 수가 스냅샷에 남지 않는다");
        total += amount;
    }
    assert_eq!(total, 240_000);
    let g = t.db.read(|c| repo::policy::grant_list(c, t.year, "FREE_VOUCHER")).unwrap();
    assert!(g[0].unlimited);
}

/// 지원금 사용 대장은 재원 지정이 반영된 배분을 그대로 읽는다 (사례 A → 이용권 9,700).
#[test]
fn 사용대장에는_환불을_반영한_순사용액이_나온다() {
    let t = T::new();
    t.policy(10_000, 0);
    let ws = t.ws("4월", "2026-04-01", "2026-04-30");
    let st = t.student(1, "김가명");
    t.elig(st, Program::Voucher);
    let d = t.dept(ws, "로봇과학", vec![fee(강사료, 30_000)]);
    let e = t.enroll(ws, st, d);
    let adj = t.refund_individual(e, vec![fee(강사료, 22_700)]);
    t.split(adj, &[(강사료, 300, 0)]).unwrap();
    t.generate(ws);
    let l = t
        .db
        .read(|c| repo::ledger::ledger(c, t.year, Program::Voucher, None))
        .unwrap();
    let row = l.rows.iter().find(|r| r.student_id == st).unwrap();
    assert_eq!((row.total, row.limit, row.remaining), (9_700, Some(10_000), Some(300)));
    let lines = t
        .db
        .read(|c| repo::ledger::lines(c, t.year, Program::Voucher, None, Some(st)))
        .unwrap();
    assert_eq!(lines.iter().map(|x| x.amount).sum::<i64>(), 9_700);
}

/// 무제한 자유수강권 80,000 / 70,000 / 90,000 에서 5월 10,000 을 자유수강권으로 환불 → 누적 230,000.
#[test]
fn 무제한_자유수강권_환불후_누적() {
    let t = T::new();
    t.policy(0, 0);
    let st = t.student(1, "이가명");
    t.elig(st, Program::FreeVoucher);
    t.db
        .write(|c| {
            repo::policy::grant_save(
                c,
                t.year,
                &GrantInput {
                    student_id: st,
                    program: "FREE_VOUCHER".into(),
                    period_id: None,
                    amount: 0,
                    reason: None,
                    unlimited: true,
                },
            )
        })
        .unwrap();
    let mut last = (0, 0);
    for (name, s, e, amount) in [
        ("3월", "2026-03-01", "2026-03-31", 80_000),
        ("4월", "2026-04-01", "2026-04-30", 70_000),
        ("5월", "2026-05-01", "2026-05-31", 90_000),
    ] {
        let ws = t.ws(name, s, e);
        let d = t.dept(ws, "로봇과학", vec![fee(강사료, amount)]);
        let en = t.enroll(ws, st, d);
        t.generate(ws);
        last = (ws, en);
    }
    let l = t.db.read(|c| repo::ledger::ledger(c, t.year, Program::FreeVoucher, None)).unwrap();
    let row = l.rows.iter().find(|r| r.student_id == st).unwrap();
    assert_eq!((row.total, row.limit, row.remaining, row.unlimited), (240_000, None, None, true));

    let adj = t.refund_individual(last.1, vec![fee(강사료, 80_000)]);
    t.split(adj, &[(강사료, 0, 10_000)]).unwrap();
    t.generate(last.0);
    assert_eq!(t.funds(last.0), (0, 0, 80_000));
    let l = t.db.read(|c| repo::ledger::ledger(c, t.year, Program::FreeVoucher, None)).unwrap();
    let row = l.rows.iter().find(|r| r.student_id == st).unwrap();
    assert_eq!(row.total, 230_000);
    assert!(l.stale.is_empty());
}
