//! 정산 엔진 (설계안 6·7장).
//!
//! **DB에 의존하지 않는 순수 함수다.** 입력도 출력도 평범한 구조체이므로
//! 어떤 경계값이든 DB 없이 시험할 수 있다. 이 파일이 이 프로그램에서 가장
//! 중요한 코드이며, 여기서 1원이 틀리면 회계 문제가 된다.
//!
//! ## 지키는 것
//!
//! 1. **불변식** — 모든 (수강 × 비용항목)에 대해
//!    `Σ 배분액 == charge.amount`. 1원도 사라지거나 생기지 않는다.
//! 2. **나눗셈이 없다** — `min(잔액, 금액)`의 뺄셈만 쓰므로 반올림 오차가
//!    원천적으로 생기지 않는다.
//! 3. **결정적이다** — 같은 입력이면 언제나 같은 출력이다. 정렬 키에 동점이
//!    없도록 `(부서순위, 항목순위, 부서id, 항목코드, 수강id)` 다섯을 쓴다.
//! 4. **제도를 끝까지 순회한다** — 이용권이 소진되었다고 그 자리에서 학부모
//!    부담으로 확정하지 않는다. 적용 가능한 제도를 모두 거친 뒤에 남은 금액의
//!    재원을 정한다.

use std::collections::HashMap;

use crate::domain::{Fund, Origin, Program};

// ─────────────────────────────────────────────── 입력

/// 차감 대상 한 칸 — 수강 하나의 비용항목 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargeUnit {
    pub enrollment_id: i64,
    pub department_id: i64,
    pub item_code: String,
    pub amount: i64,
}

/// 제도 하나에 대한 이 학생의 상태.
///
/// `eligible`이 false면 자격이 없는 것이고, true인데 `available`이 0이면
/// 자격은 있으나 이미 다 쓴 것이다. **둘은 다르게 다뤄진다** —
/// 자격이 있으면 남은 금액의 재원이 `VOUCHER_OVER`가 된다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Budget {
    pub eligible: bool,
    pub available: i64,
}

impl Budget {
    pub fn none() -> Self {
        Self {
            eligible: false,
            available: 0,
        }
    }
    pub fn of(available: i64) -> Self {
        Self {
            eligible: true,
            available,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StudentInput {
    pub student_id: i64,
    pub charges: Vec<ChargeUnit>,
    pub voucher: Budget,
    pub free_voucher: Budget,
}

impl StudentInput {
    fn budget(&self, program: Program) -> Budget {
        match program {
            Program::Voucher => self.voucher,
            Program::FreeVoucher => self.free_voucher,
        }
    }
}

/// 차감 순서와 제도 순서.
#[derive(Debug, Clone)]
pub struct Config {
    pub program_order: Vec<Program>,
    dept_rank: HashMap<i64, usize>,
    item_rank: HashMap<String, usize>,
}

impl Config {
    /// * `dept_order` — 부서 id를 차감할 차례대로
    /// * `item_order` — 비용항목 코드를 차감할 차례대로
    ///
    /// 목록에 없는 부서·항목은 **맨 뒤**로 간다. 그 안에서는 id·코드 순이라
    /// 결과가 실행할 때마다 달라지지 않는다.
    pub fn new(program_order: Vec<Program>, dept_order: &[i64], item_order: &[String]) -> Self {
        Self {
            program_order,
            dept_rank: dept_order
                .iter()
                .enumerate()
                .map(|(i, id)| (*id, i))
                .collect(),
            item_rank: item_order
                .iter()
                .enumerate()
                .map(|(i, c)| (c.clone(), i))
                .collect(),
        }
    }

    pub fn dept_rank(&self, id: i64) -> usize {
        self.dept_rank.get(&id).copied().unwrap_or(usize::MAX)
    }

    pub fn item_rank(&self, code: &str) -> usize {
        self.item_rank.get(code).copied().unwrap_or(usize::MAX)
    }
}

// ─────────────────────────────────────────────── 출력

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alloc {
    pub enrollment_id: i64,
    pub department_id: i64,
    pub item_code: String,
    pub fund: Fund,
    pub origin: Origin,
    pub amount: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Used {
    pub voucher: i64,
    pub free_voucher: i64,
}

impl Used {
    fn add(&mut self, program: Program, amount: i64) {
        match program {
            Program::Voucher => self.voucher += amount,
            Program::FreeVoucher => self.free_voucher += amount,
        }
    }

    pub fn of(&self, program: Program) -> i64 {
        match program {
            Program::Voucher => self.voucher,
            Program::FreeVoucher => self.free_voucher,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StudentResult {
    pub allocs: Vec<Alloc>,
    pub used: Used,
}

// ─────────────────────────────────────────────── 엔진

struct Unit<'a> {
    key: (usize, usize, i64, &'a str, i64),
    charge: &'a ChargeUnit,
    remain: i64,
}

/// 한 학생의 이번 작업공간 금액을 재원별로 나눈다.
pub fn settle_student(input: &StudentInput, cfg: &Config) -> StudentResult {
    // 1) 차감 단위를 우선순위대로 한 줄로 세운다. 0원 항목은 배분할 것이 없다.
    let mut units: Vec<Unit> = input
        .charges
        .iter()
        .filter(|c| c.amount > 0)
        .map(|c| Unit {
            key: (
                cfg.dept_rank(c.department_id),
                cfg.item_rank(&c.item_code),
                c.department_id,
                c.item_code.as_str(),
                c.enrollment_id,
            ),
            charge: c,
            remain: c.amount,
        })
        .collect();
    units.sort_by(|a, b| a.key.cmp(&b.key));

    let mut out: Vec<Alloc> = Vec::new();
    let mut used = Used::default();

    // 이 학생이 자격을 가진 제도 가운데 **마지막으로 거친** 것.
    // 남은 금액의 origin이 여기서 정해진다 (아래 3번 참고).
    let mut last_eligible: Option<Program> = None;

    // 2) 제도를 설정된 순서대로 소진한다.
    //    이용권이 끝났다고 여기서 학부모 부담을 확정하지 않는다.
    for program in &cfg.program_order {
        let budget = input.budget(*program);
        if !budget.eligible {
            continue;
        }
        last_eligible = Some(*program);

        let mut left = budget.available.max(0);
        if left == 0 {
            continue; // 자격은 있으나 이미 다 썼다
        }
        for u in units.iter_mut() {
            if left == 0 {
                break;
            }
            let use_amt = left.min(u.remain);
            if use_amt > 0 {
                out.push(Alloc {
                    enrollment_id: u.charge.enrollment_id,
                    department_id: u.charge.department_id,
                    item_code: u.charge.item_code.clone(),
                    fund: program.fund(),
                    origin: Origin::Plain,
                    amount: use_amt,
                });
                u.remain -= use_amt;
                left -= use_amt;
                used.add(*program, use_amt);
            }
        }
    }

    // 3) 모든 제도를 거치고도 남은 금액만 학부모 부담이 된다.
    //
    //    재원(fund) — 이용권 **자격**이 있으면 초과금(VOUCHER_OVER),
    //                 없으면 일반 수익자(SELF_PAY).
    //    사연(origin) — 이 학생이 거친 마지막 제도.
    //                 자격만 있으면(잔액 0이어도) 거친 것으로 본다.
    //
    //    그래서 두 제도를 모두 가진 학생의 남은 금액은
    //    `VOUCHER_OVER` + `FREE_EXHAUSTED`가 된다. 품의에서는 이용권 대상자의
    //    초과금이고, 내역으로는 자유수강권까지 쓴 뒤 남은 것이라는 뜻이다.
    let fund = if input.voucher.eligible {
        Fund::VoucherOver
    } else {
        Fund::SelfPay
    };
    let origin = match last_eligible {
        None => Origin::Plain,
        Some(Program::Voucher) => Origin::VoucherExhausted,
        Some(Program::FreeVoucher) => Origin::FreeExhausted,
    };

    for u in units.iter().filter(|u| u.remain > 0) {
        out.push(Alloc {
            enrollment_id: u.charge.enrollment_id,
            department_id: u.charge.department_id,
            item_code: u.charge.item_code.clone(),
            fund,
            origin,
            amount: u.remain,
        });
    }

    StudentResult { allocs: out, used }
}

// ─────────────────────────────────────────────── 재원별 환불 (v0.1.13)

/// 사람이 재원을 정한 환불 한 칸 — (수강 × 항목).
///
/// `total`은 이 칸의 환불액(이미 charge에서 빠졌다), `voucher`·`free_voucher`는
/// 그 가운데 지원금에서 돌려준 몫이다. 수익자 몫은 `total − voucher − free_voucher`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefundUnit {
    pub enrollment_id: i64,
    pub department_id: i64,
    pub item_code: String,
    pub total: i64,
    pub voucher: i64,
    pub free_voucher: i64,
}

/// 환불 전 배분에서 한 칸의 재원별 금액.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnitFunds {
    /// 수익자(SELF_PAY + VOUCHER_OVER)
    pub self_pay: i64,
    pub voucher: i64,
    pub free_voucher: i64,
}

fn is_self(f: Fund) -> bool {
    matches!(f, Fund::SelfPay | Fund::VoucherOver)
}

/// 한 칸의 재원별 합계.
pub fn unit_funds(allocs: &[Alloc], enrollment_id: i64, item_code: &str) -> UnitFunds {
    let mut out = UnitFunds::default();
    for a in allocs
        .iter()
        .filter(|a| a.enrollment_id == enrollment_id && a.item_code == item_code)
    {
        match a.fund {
            Fund::Voucher => out.voucher += a.amount,
            Fund::FreeVoucher => out.free_voucher += a.amount,
            _ => out.self_pay += a.amount,
        }
    }
    out
}

/// 환불하기 **전** charge — 지금 charge 에 재원을 정한 환불액을 되돌려 더한다.
pub fn pre_refund_input(input: &StudentInput, refunds: &[RefundUnit]) -> StudentInput {
    let mut pre = input.clone();
    for r in refunds.iter().filter(|r| r.total > 0) {
        match pre
            .charges
            .iter_mut()
            .find(|c| c.enrollment_id == r.enrollment_id && c.item_code == r.item_code)
        {
            Some(c) => c.amount += r.total,
            // 전액 환불이면 지금 charge 가 0원이라 정산 대상에 없다
            None => pre.charges.push(ChargeUnit {
                enrollment_id: r.enrollment_id,
                department_id: r.department_id,
                item_code: r.item_code.clone(),
                amount: r.total,
            }),
        }
    }
    pre
}

/// 재원을 정한 환불이 있는 학생의 정산.
///
/// ```text
/// 1) 환불 전 charge(지금 charge + 환불액)로 평소처럼 배분한다   ← 기존 엔진 그대로
/// 2) 환불한 칸에서 사람이 정한 재원을 뺀다 (그 칸에 있는 만큼)
/// 3) 그 칸에 그 재원이 모자라 다른 재원을 대신 뺐다면, 학생의 다른 칸에서 두 재원을
///    맞바꿔 **학생 전체 재원 합계**를 맞춘다 (v0.1.14)
/// ```
///
/// ## 상한은 학생 전체 재원이다 (v0.1.14)
///
/// 방과후드림은 학생 전체 환불액을 재원별로 나눈다. 그래서 "강사료에서 수익자 7,000"
/// 처럼 그 칸의 환불 전 수익자 배분이 0원이어도, 학생 전체 수익자 부담이 충분하면
/// 받아들여야 한다. 검사하는 것은
///
/// * 항목마다 — 음수 없음, 지원금 몫의 합 ≤ 그 항목 환불액
/// * 학생 전체 — 재원별 환불 합 ≤ 환불 전 그 재원의 학생 전체 금액
///
/// 결과는 언제나 `환불 전 재원 합계 − 사람이 정한 재원별 환불액` 이다. 총액은 charge 쪽
/// 에서 한 번만 줄었고, 여기서는 그 감소를 어느 재원의 감소로 볼지만 정하므로 칸마다
/// 합은 지금 charge 와 같다 (`verify`로 확인한다).
///
/// 2)만으로 맞는 경우(v0.1.13 에서 받아들이던 모든 입력)는 3)이 아무것도 하지 않으므로
/// 결과가 예전과 같다. 환불하지 않은 칸은 3)에서 맞바꿀 때만 바뀐다. 지원금 환불로 빈
/// 몫을 다시 채우지 않는다 — 방과후드림이 그 돈을 실제로 돌려주었기 때문이다.
pub fn settle_with_refunds(
    input: &StudentInput,
    cfg: &Config,
    refunds: &[RefundUnit],
) -> Result<StudentResult, String> {
    let pre_input = pre_refund_input(input, refunds);
    let pre = settle_student(&pre_input, cfg);
    let mut allocs = pre.allocs;

    // ── 검사: 항목마다
    let mut want = UnitFunds::default(); // 학생 전체 재원별 환불 합
    for r in refunds {
        if r.voucher < 0 || r.free_voucher < 0 || r.total < 0 {
            return Err(format!("{}: 환불액은 0원 이상이어야 합니다.", r.item_code));
        }
        let self_refund = r.total - r.voucher - r.free_voucher;
        if self_refund < 0 {
            return Err(format!(
                "{}: 재원별 환불액의 합이 총 환불액 {}원을 넘습니다.",
                r.item_code,
                won(r.total)
            ));
        }
        want.self_pay += self_refund;
        want.voucher += r.voucher;
        want.free_voucher += r.free_voucher;
    }

    // ── 검사: 학생 전체 (환불 전 재원 합계가 상한)
    let had = total_funds(&allocs);
    for (w, h, what) in [
        (want.self_pay, had.self_pay, "수익자 부담금"),
        (want.voucher, had.voucher, "방과후 이용권"),
        (want.free_voucher, had.free_voucher, "자유수강권"),
    ] {
        if w > h {
            return Err(format!(
                "{what}은 환불 전 전체 사용액 {}원까지 환불할 수 있습니다 (지정 {}원).",
                won(h),
                won(w)
            ));
        }
    }
    let target = UnitFunds {
        self_pay: had.self_pay - want.self_pay,
        voucher: had.voucher - want.voucher,
        free_voucher: had.free_voucher - want.free_voucher,
    };

    // 남는 금액을 새로 담을 때의 수익자 재원 · 사연 — 엔진(settle_student)과 같은 규칙
    let self_fund = if input.voucher.eligible {
        Fund::VoucherOver
    } else {
        Fund::SelfPay
    };
    let self_origin = cfg
        .program_order
        .iter()
        .rev()
        .find(|p| input.budget(**p).eligible)
        .map(|p| match p {
            Program::Voucher => Origin::VoucherExhausted,
            Program::FreeVoucher => Origin::FreeExhausted,
        })
        .unwrap_or(Origin::Plain);

    // ── 2) 환불한 칸에서 뺀다. 정한 재원이 그 칸에 모자라면 그 칸의 다른 재원에서 뺀다
    for r in refunds {
        let self_refund = r.total - r.voucher - r.free_voucher;
        let mut excess = 0;
        for (cls, amount) in [
            (Cls::Voucher, r.voucher),
            (Cls::Free, r.free_voucher),
            (Cls::Own, self_refund),
        ] {
            excess += amount - take(&mut allocs, r, cls, amount);
        }
        for cls in [Cls::Own, Cls::Voucher, Cls::Free] {
            if excess == 0 {
                break;
            }
            excess -= take(&mut allocs, r, cls, excess);
        }
        if excess > 0 {
            return Err(format!("{}: 환불액이 환불 전 금액보다 많습니다.", r.item_code));
        }
    }
    allocs.retain(|a| a.amount > 0);

    // ── 3) 학생 전체 재원 합계를 목표에 맞춘다 — 칸 안에서 재원을 맞바꾼다 (칸 합은 그대로)
    let mut units: Vec<((usize, usize, i64, String, i64), i64, i64, String)> = allocs
        .iter()
        .map(|a| {
            (
                (
                    cfg.dept_rank(a.department_id),
                    cfg.item_rank(&a.item_code),
                    a.department_id,
                    a.item_code.clone(),
                    a.enrollment_id,
                ),
                a.enrollment_id,
                a.department_id,
                a.item_code.clone(),
            )
        })
        .collect();
    units.sort();
    units.dedup();
    for _ in 0..3 {
        let now = total_funds(&allocs);
        let diff = |c: Cls| c.of(&now) - c.of(&target); // + 많다, − 모자라다
        let over = [Cls::Own, Cls::Voucher, Cls::Free]
            .into_iter()
            .find(|c| diff(*c) > 0);
        let under = [Cls::Voucher, Cls::Free, Cls::Own]
            .into_iter()
            .find(|c| diff(*c) < 0);
        let (Some(over), Some(under)) = (over, under) else {
            break;
        };
        let mut left = diff(over).min(-diff(under));
        // 지원금을 채울 때는 우선순위 높은 칸부터(엔진과 같은 방향), 덜어 낼 때는 낮은 칸부터
        let order: Vec<&(_, i64, i64, String)> = if under == Cls::Own {
            units.iter().rev().collect()
        } else {
            units.iter().collect()
        };
        for (_, e, d, i) in order {
            if left == 0 {
                break;
            }
            let unit = RefundUnit {
                enrollment_id: *e,
                department_id: *d,
                item_code: i.clone(),
                total: 0,
                voucher: 0,
                free_voucher: 0,
            };
            let moved = take(&mut allocs, &unit, over, left);
            if moved == 0 {
                continue;
            }
            left -= moved;
            let fund = match under {
                Cls::Own => self_fund,
                Cls::Voucher => Fund::Voucher,
                Cls::Free => Fund::FreeVoucher,
            };
            match allocs
                .iter_mut()
                .find(|a| a.enrollment_id == *e && a.item_code == *i && a.fund == fund)
            {
                Some(a) => a.amount += moved,
                None => allocs.push(Alloc {
                    enrollment_id: *e,
                    department_id: *d,
                    item_code: i.clone(),
                    fund,
                    origin: if under == Cls::Own {
                        self_origin
                    } else {
                        Origin::Plain
                    },
                    amount: moved,
                }),
            }
        }
    }
    allocs.retain(|a| a.amount > 0);
    if total_funds(&allocs) != target {
        return Err("재원별 환불액을 배분에 맞추지 못했습니다.".into());
    }

    let mut used = Used::default();
    for a in &allocs {
        match a.fund {
            Fund::Voucher => used.voucher += a.amount,
            Fund::FreeVoucher => used.free_voucher += a.amount,
            _ => {}
        }
    }
    Ok(StudentResult { allocs, used })
}

/// 수익자(SELF_PAY + VOUCHER_OVER) · 이용권 · 자유수강권 세 갈래.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cls {
    Own,
    Voucher,
    Free,
}

impl Cls {
    fn has(self, f: Fund) -> bool {
        match self {
            Cls::Own => is_self(f),
            Cls::Voucher => f == Fund::Voucher,
            Cls::Free => f == Fund::FreeVoucher,
        }
    }
    fn of(self, u: &UnitFunds) -> i64 {
        match self {
            Cls::Own => u.self_pay,
            Cls::Voucher => u.voucher,
            Cls::Free => u.free_voucher,
        }
    }
}

/// 한 칸에서 그 갈래를 `amount` 까지 덜어 낸다. 실제로 덜어 낸 금액.
fn take(allocs: &mut [Alloc], unit: &RefundUnit, cls: Cls, amount: i64) -> i64 {
    let mut left = amount;
    for a in allocs.iter_mut().filter(|a| {
        a.enrollment_id == unit.enrollment_id && a.item_code == unit.item_code && cls.has(a.fund)
    }) {
        let d = left.min(a.amount);
        a.amount -= d;
        left -= d;
    }
    amount - left
}

/// 학생 전체 재원별 합계.
pub fn total_funds(allocs: &[Alloc]) -> UnitFunds {
    let mut out = UnitFunds::default();
    for a in allocs {
        match a.fund {
            Fund::Voucher => out.voucher += a.amount,
            Fund::FreeVoucher => out.free_voucher += a.amount,
            _ => out.self_pay += a.amount,
        }
    }
    out
}

/// 1234567 → "1,234,567" (오류 문장용)
fn won(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// 불변식 검사 — `Σ 배분액 == charge.amount`가 모든 칸에서 성립하는가.
///
/// 정산을 저장하기 **전에** 부른다. 어긋나면 아무것도 저장하지 않는다.
pub fn verify(charges: &[ChargeUnit], allocs: &[Alloc]) -> Result<(), String> {
    let mut want: HashMap<(i64, &str), i64> = HashMap::new();
    for c in charges {
        *want.entry((c.enrollment_id, c.item_code.as_str())).or_insert(0) += c.amount;
    }
    let mut got: HashMap<(i64, &str), i64> = HashMap::new();
    for a in allocs {
        if a.amount <= 0 {
            return Err(format!(
                "0원 이하 배분이 있습니다 (수강 {}, {})",
                a.enrollment_id, a.item_code
            ));
        }
        *got.entry((a.enrollment_id, a.item_code.as_str())).or_insert(0) += a.amount;
    }
    for (k, v) in &want {
        let g = got.get(k).copied().unwrap_or(0);
        if g != *v {
            return Err(format!(
                "금액이 맞지 않습니다 (수강 {}, {}): 원본 {v}원 / 배분 {g}원",
                k.0, k.1
            ));
        }
    }
    for k in got.keys() {
        if !want.contains_key(k) {
            return Err(format!(
                "원본에 없는 배분이 있습니다 (수강 {}, {})",
                k.0, k.1
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "settle_tests.rs"]
mod tests;
