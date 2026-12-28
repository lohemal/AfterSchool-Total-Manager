//! 취소와 무관한 환불 · 조정 (v0.1.13).
//!
//! 휴강 · 수업일수 감소 · 재료비 반환처럼 **수강을 취소하지 않고** 돈을 돌려주는 일.
//! 새 엔진 · 새 표를 만들지 않는다. 이미 있는 두 길을 한 트랜잭션으로 잇는다.
//!
//! ```text
//! 1) adjustment::update_fees_with_delta   금액을 줄이고 '개별 조정(INDIVIDUAL)' 환불 기록
//!                                          (수강은 ACTIVE 그대로, 변경이력 ADJUST_ADD)
//! 2) refund_fund::save                     그 기록에 재원별 환불액
//! ```
//!
//! 그래서 지우기 · 원복(금액 되돌림 + 재원 지정 삭제) · 정산 낡음 · 재정산 반영이 모두
//! 기존 개별 조정 기록과 똑같이 동작한다. 어느 하나라도 틀리면 금액도 기록도 남지 않는다.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::domain::Fund;
use crate::error::{AppError, AppResult};
use crate::model::{DeltaRegister, Fee};
use crate::repo;
use crate::repo::enrollment::{dept_label, won};
use crate::repo::refund_fund::RefundFundInput;

/// 수강 한 건의 항목 하나 — 지금 금액과 지금 재원별 배분.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustItem {
    pub item_code: String,
    pub item_name: String,
    pub charge: i64,
    pub self_pay: i64,
    pub voucher: i64,
    pub free_voucher: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustTarget {
    pub enrollment_id: i64,
    pub dept_label: String,
    pub items: Vec<AdjustItem>,
}

/// 수강중 부서들 + 이 학생의 **학생 전체** 환불 전 재원 합계 (v0.1.14 — 재원별 환불 상한).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustTargets {
    pub total_self_pay: i64,
    pub total_voucher: i64,
    pub total_free_voucher: i64,
    pub list: Vec<AdjustTarget>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundAdjustInput {
    pub enrollment_id: i64,
    /// 항목별 환불액
    pub refunds: Vec<Fee>,
    pub occurred_on: String,
    pub note: String,
    /// 항목별 지원금 환불 몫 (수익자 몫은 나머지)
    pub funds: Vec<RefundFundInput>,
}

/// 이 학생이 이 작업공간에서 **수강중인** 수강 건과 항목별 지금 금액 · 재원.
pub fn targets(conn: &Connection, workspace_id: i64, student_id: i64) -> AppResult<AdjustTargets> {
    let items = repo::cost_items(conn)?;
    let mut st = conn.prepare(
        "SELECT e.id, d.name, d.class_name FROM enrollment e
           JOIN department d ON d.id = e.department_id
          WHERE e.workspace_id = ?1 AND e.student_id = ?2 AND e.status = 'ACTIVE'
          ORDER BY d.name, d.class_name, e.id",
    )?;
    let rows: Vec<(i64, String, String)> = st
        .query_map(params![workspace_id, student_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    drop(st);
    let allocs = repo::settle::current_funds(conn, workspace_id, student_id)?;
    let mut out = Vec::new();
    for (eid, name, class) in rows {
        let e = repo::enrollment::get(conn, eid, &items)?;
        let mut list = Vec::new();
        for it in &items {
            let charge = e.fees.iter().find(|f| f.item_code == it.code).map(|f| f.amount).unwrap_or(0);
            let mut x = AdjustItem {
                item_code: it.code.clone(),
                item_name: it.name.clone(),
                charge,
                self_pay: 0,
                voucher: 0,
                free_voucher: 0,
            };
            for a in allocs.iter().filter(|a| a.enrollment_id == eid && a.item_code == it.code) {
                match a.fund {
                    Fund::Voucher => x.voucher += a.amount,
                    Fund::FreeVoucher => x.free_voucher += a.amount,
                    _ => x.self_pay += a.amount,
                }
            }
            list.push(x);
        }
        out.push(AdjustTarget {
            enrollment_id: eid,
            dept_label: dept_label(&name, &class),
            items: list,
        });
    }
    let t = crate::domain::settle::total_funds(&allocs);
    Ok(AdjustTargets {
        total_self_pay: t.self_pay,
        total_voucher: t.voucher,
        total_free_voucher: t.free_voucher,
        list: out,
    })
}

/// 환불 · 조정을 만든다. 만든 환불 기록 id.
pub fn create(conn: &Connection, input: &RefundAdjustInput) -> AppResult<i64> {
    let items = repo::cost_items(conn)?;
    let occurred = input.occurred_on.trim();
    if occurred.is_empty() {
        return Err(AppError::invalid("발생일을 적어 주세요."));
    }
    if input.note.trim().is_empty() {
        return Err(AppError::invalid("사유를 적어 주세요. 예) 휴강, 수업일수 감소, 재료비 반환"));
    }
    let e = repo::enrollment::get(conn, input.enrollment_id, &items)?;
    if e.status != "ACTIVE" {
        return Err(AppError::invalid(
            "수강중인 학생만 환불·조정할 수 있습니다. 취소한 수강은 [추가징수·환불 관리]의 취소 환불 기록에서 재원을 지정하세요.",
        ));
    }

    let mut fees = Vec::new();
    let mut total = 0;
    for r in input.refunds.iter().filter(|r| r.amount != 0) {
        let it = items
            .iter()
            .find(|i| i.code == r.item_code)
            .ok_or_else(|| AppError::invalid("알 수 없는 비용항목입니다."))?;
        let now = e.fees.iter().find(|f| f.item_code == r.item_code).map(|f| f.amount).unwrap_or(0);
        if r.amount < 0 {
            return Err(AppError::invalid(format!("{}: 환불액은 0원 이상이어야 합니다.", it.name)));
        }
        if r.amount > now {
            return Err(AppError::invalid(format!(
                "{}: 환불액 {}원이 지금 금액 {}원보다 많습니다.",
                it.name,
                won(r.amount),
                won(now)
            )));
        }
        fees.push(Fee {
            item_code: r.item_code.clone(),
            amount: now - r.amount,
        });
        total += r.amount;
    }
    if total == 0 {
        return Err(AppError::invalid("환불액을 한 항목 이상 적어 주세요."));
    }

    let ids = repo::adjustment::update_fees_with_delta(
        conn,
        input.enrollment_id,
        &fees,
        input.note.trim(),
        &DeltaRegister {
            register: true,
            occurred_on: Some(occurred.to_string()),
            note: Some(input.note.trim().to_string()),
        },
        &items,
    )?;
    // 금액이 줄기만 했으므로 환불 기록 하나만 생긴다
    let id = *ids
        .first()
        .ok_or_else(|| AppError::invalid("환불 기록을 만들지 못했습니다."))?;
    repo::refund_fund::save(conn, id, &input.funds)?;
    Ok(id)
}
