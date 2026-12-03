//! 환불의 재원 지정 (v0.1.13).
//!
//! 환불 기록 하나의 항목별 환불액을 **수익자 / 방과후 이용권 / 자유수강권**으로
//! 나눈다. 아무것도 정하지 않으면 수익자 우선(예전 그대로)이다.
//!
//! 저장하는 것은 지원금 몫뿐이다(`billing_adjustment_fund`). 수익자 몫은
//! `항목 환불액 − 지원금 몫`으로 낸다. 정산 엔진이 이 값을 읽어 배분에 반영한다
//! (`domain::settle::settle_with_refunds`). 표에 걸린 트리거가 정산을 낡음으로 만든다.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::repo;
use crate::repo::enrollment::won;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundFundItem {
    pub item_code: String,
    pub item_name: String,
    /// 이 항목의 총 환불액
    pub refund: i64,
    /// 이 항목의 환불 전 재원별 배분 (참고용 — v0.1.14 부터 상한이 아니다)
    pub pre_self_pay: i64,
    pub pre_voucher: i64,
    pub pre_free_voucher: i64,
    /// 지금 지정된 재원별 환불액
    pub self_pay: i64,
    pub voucher: i64,
    pub free_voucher: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundFundView {
    pub adjustment_id: i64,
    pub student_label: String,
    pub dept_label: String,
    /// 지원금 몫이 하나라도 지정되어 있는가 (아니면 수익자 우선 기본값)
    pub customized: bool,
    pub items: Vec<RefundFundItem>,
    /// 이 기록에 지정할 수 있는 학생 전체 재원별 상한 (v0.1.14) — 환불 전 학생 전체 재원
    /// 합계(같은 학생의 다른 재원 지정 환불 몫은 뺌). 항목별 `pre_*` 는 참고일 뿐 상한이 아니다.
    pub cap_self_pay: i64,
    pub cap_voucher: i64,
    pub cap_free_voucher: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundFundInput {
    pub item_code: String,
    pub voucher: i64,
    pub free_voucher: i64,
}

fn header(conn: &Connection, id: i64) -> AppResult<(String, String)> {
    let (kind, s, d): (String, String, String) = conn
        .query_row(
            "SELECT kind, student_label, dept_label FROM billing_adjustment WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("환불 기록을 찾지 못했습니다."))?;
    if kind != repo::adjustment::REFUND {
        return Err(AppError::invalid("재원은 환불 기록에만 지정할 수 있습니다."));
    }
    Ok((s, d))
}

fn split_of(conn: &Connection, id: i64, code: &str, fund: &str) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(amount), 0) FROM billing_adjustment_fund
          WHERE adjustment_id = ?1 AND item_code = ?2 AND fund = ?3",
        params![id, code, fund],
        |r| r.get(0),
    )?)
}

pub fn view(conn: &Connection, id: i64) -> AppResult<RefundFundView> {
    let (student_label, dept_label) = header(conn, id)?;
    let (pre, cap) = repo::settle::pre_refund_funds(conn, id)?;
    let mut items = Vec::new();
    let mut customized = false;
    for it in repo::cost_items(conn)? {
        let refund: i64 = conn
            .query_row(
                "SELECT amount FROM billing_adjustment_amount
                  WHERE adjustment_id = ?1 AND item_code = ?2",
                params![id, it.code],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        if refund <= 0 {
            continue;
        }
        let p = pre
            .iter()
            .find(|(c, _)| c == &it.code)
            .map(|(_, f)| *f)
            .unwrap_or_default();
        let voucher = split_of(conn, id, &it.code, "VOUCHER")?;
        let free_voucher = split_of(conn, id, &it.code, "FREE_VOUCHER")?;
        customized |= voucher + free_voucher > 0;
        items.push(RefundFundItem {
            item_code: it.code.clone(),
            item_name: it.name.clone(),
            refund,
            pre_self_pay: p.self_pay,
            pre_voucher: p.voucher,
            pre_free_voucher: p.free_voucher,
            self_pay: refund - voucher - free_voucher,
            voucher,
            free_voucher,
        });
    }
    Ok(RefundFundView {
        adjustment_id: id,
        student_label,
        dept_label,
        customized,
        cap_self_pay: cap.self_pay,
        cap_voucher: cap.voucher,
        cap_free_voucher: cap.free_voucher,
        items,
    })
}

/// 재원별 환불액을 저장한다. 모든 항목을 검사한 뒤에만 쓴다(하나라도 틀리면 아무것도
/// 바꾸지 않는다). 지원금 몫이 모두 0이면 지정을 지운 것과 같다(수익자 우선).
pub fn save(conn: &Connection, id: i64, input: &[RefundFundInput]) -> AppResult<RefundFundView> {
    let current = view(conn, id)?;
    for inp in input {
        let Some(it) = current.items.iter().find(|i| i.item_code == inp.item_code) else {
            if inp.voucher != 0 || inp.free_voucher != 0 {
                return Err(AppError::invalid("환불액이 없는 항목에는 재원을 지정할 수 없습니다."));
            }
            continue;
        };
        let name = &it.item_name;
        if inp.voucher < 0 || inp.free_voucher < 0 {
            return Err(AppError::invalid(format!("{name}: 환불액은 0원 이상이어야 합니다.")));
        }
        let self_pay = it.refund - inp.voucher - inp.free_voucher;
        if self_pay < 0 {
            return Err(AppError::invalid(format!(
                "{name}: 재원별 환불액의 합이 총 환불액 {}원을 넘습니다.",
                won(it.refund)
            )));
        }
    }

    conn.execute(
        "DELETE FROM billing_adjustment_fund WHERE adjustment_id = ?1",
        params![id],
    )?;
    for inp in input {
        for (fund, amount) in [("VOUCHER", inp.voucher), ("FREE_VOUCHER", inp.free_voucher)] {
            if amount > 0 {
                conn.execute(
                    "INSERT INTO billing_adjustment_fund (adjustment_id, item_code, fund, amount)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![id, inp.item_code, fund, amount],
                )?;
            }
        }
    }
    conn.execute(
        "UPDATE billing_adjustment SET updated_at = datetime('now', 'localtime') WHERE id = ?1",
        params![id],
    )?;
    // 상한은 학생 전체 재원으로 본다 (v0.1.14) — 정산과 같은 엔진으로. 틀리면 오류가
    // 나고, 부르는 쪽 트랜잭션이 통째로 되돌린다(금액 · 기록 · 재원 지정 모두).
    let (ws, sid): (i64, i64) = conn.query_row(
        "SELECT workspace_id, student_id FROM billing_adjustment WHERE id = ?1",
        params![id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    repo::settle::check_student_refunds(conn, ws, sid, Some(id))?;
    view(conn, id)
}

/// 기록별 지원금 환불 합 `(이용권, 자유수강권)` — 목록 표시용.
pub fn totals(conn: &Connection, workspace_id: i64) -> AppResult<Vec<(i64, i64, i64)>> {
    let mut st = conn.prepare(
        "SELECT f.adjustment_id,
                SUM(CASE WHEN f.fund = 'VOUCHER' THEN f.amount ELSE 0 END),
                SUM(CASE WHEN f.fund = 'FREE_VOUCHER' THEN f.amount ELSE 0 END)
           FROM billing_adjustment_fund f
           JOIN billing_adjustment a ON a.id = f.adjustment_id
          WHERE a.workspace_id = ?1
          GROUP BY f.adjustment_id",
    )?;
    let rows = st
        .query_map(params![workspace_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

#[cfg(test)]
#[path = "refund_fund_tests.rs"]
mod tests;
