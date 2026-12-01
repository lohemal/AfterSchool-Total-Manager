//! 지원금 사용 대장 (v0.1.13) — 여러 작업공간에 걸친 학생별 지원금 사용 현황.
//!
//! **새로 계산하지 않는다.** 작업공간마다 최신 정산(`is_latest = 1`)의 배분
//! (`settlement_alloc`)을 모아 보여 줄 뿐이다. 정산 엔진이 이전 사용액을 셀 때와
//! 같은 자료이므로, 대장의 누적은 엔진이 본 누적과 같다. 환불 보정도 이미 배분에
//! 들어가 있어 여기서 다시 빼지 않는다.
//!
//! * 방과후 지원금 = 재원 `VOUCHER` (초과금 `VOUCHER_OVER`는 학부모 부담이라 넣지 않는다)
//! * 자유수강권     = 재원 `FREE_VOUCHER`
//!
//! 정산이 낡았거나 없는 작업공간은 이름을 모아 `stale`로 알린다 — 그 칸의 숫자는
//! 마지막 정산 기준이다.
//!
//! ## 한도
//!
//! * 학년도 전체 — 연간 한도 (학생별 연간 예외가 있으면 그 금액)
//! * 지원기간 하나 — 그 기간이 시작될 때의 사용 가능액. `domain::support::availability`
//!   를 그대로 쓴다: 기간 한도(학생별 기간 예외) + 이월(이월 허용 정책일 때 앞선 기간의
//!   남은 한도), 다만 연간 한도에서 앞선 사용액을 뺀 몫을 넘지 않는다.
//! * 연간 예외가 '무제한'이면 한도 · 잔액이 없다(`None`). 큰 숫자로 바꾸지 않는다.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::domain::support::{self, PeriodRow};
use crate::domain::Program;
use crate::error::{AppError, AppResult};
use crate::repo;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerPeriod {
    pub id: i64,
    pub seq: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub limit_amount: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerColumn {
    pub workspace_id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    /// `repo::settle::status` 의 상태 (`FRESH` | `STALE_*` | `NONE`)
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerRow {
    pub student_id: i64,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    /// 지원대상자로 올라 있는가 (아니면 사용 기록만 있는 학생)
    pub eligible: bool,
    /// `columns`와 같은 차례의 작업공간별 사용액
    pub usage: Vec<i64>,
    pub total: i64,
    /// 무제한이면 `None`
    pub limit: Option<i64>,
    /// 한도 − 누적. 무제한이면 `None`
    pub remaining: Option<i64>,
    pub unlimited: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ledger {
    pub program: String,
    pub program_label: String,
    pub has_policy: bool,
    pub carryover: bool,
    pub periods: Vec<LedgerPeriod>,
    /// 고른 지원기간. `None`이면 학년도 전체
    pub period_id: Option<i64>,
    pub period_name: String,
    pub columns: Vec<LedgerColumn>,
    pub rows: Vec<LedgerRow>,
    /// 정산이 최신이 아닌(낡음 · 없음) 작업공간 이름
    pub stale: Vec<String>,
}

/// 상세내역 한 줄 — 학생 · 작업공간 · 부서 · 항목.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerLine {
    pub student_id: i64,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    pub workspace_id: i64,
    pub workspace_name: String,
    pub dept_label: String,
    pub item_code: String,
    pub item_name: String,
    pub amount: i64,
}

/// 학생 한 명의 작업공간별 흐름.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerFlow {
    pub workspace_id: i64,
    pub workspace_name: String,
    pub before: i64,
    pub used: i64,
    pub cumulative: i64,
    /// 무제한이면 `None`
    pub remaining: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerStudent {
    pub row: LedgerRow,
    pub flows: Vec<LedgerFlow>,
    pub lines: Vec<LedgerLine>,
}

/// 화면 이름. 정산 화면의 '방과후 이용권'과 달리 대장은 '방과후 지원금'으로 부른다.
pub fn program_label(program: Program) -> &'static str {
    match program {
        Program::Voucher => "방과후 지원금",
        Program::FreeVoucher => "자유수강권",
    }
}

pub fn parse_program(code: &str) -> AppResult<Program> {
    Program::from_code(code).ok_or_else(|| AppError::invalid("알 수 없는 지원제도입니다."))
}

struct Ws {
    id: i64,
    name: String,
    start: String,
    end: String,
}

/// 대장 본표.
pub fn ledger(
    conn: &Connection,
    year_id: i64,
    program: Program,
    period_id: Option<i64>,
) -> AppResult<Ledger> {
    let code = program.code();

    // ── 정책 · 지원기간
    let policy: Option<(i64, i64, bool)> = conn
        .query_row(
            "SELECT id, annual_limit, carryover FROM support_policy
              WHERE year_id = ?1 AND program = ?2",
            params![year_id, code],
            |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? == 1)),
        )
        .optional()?;
    let (annual_limit, carryover) = policy.map(|p| (p.1, p.2)).unwrap_or((0, false));
    let periods: Vec<LedgerPeriod> = match policy {
        Some((pid, _, _)) => {
            let mut st = conn.prepare(
                "SELECT id, seq, name, start_date, end_date, limit_amount
                   FROM support_period WHERE policy_id = ?1 ORDER BY seq",
            )?;
            let rows = st
                .query_map(params![pid], |r| {
                    Ok(LedgerPeriod {
                        id: r.get(0)?,
                        seq: r.get(1)?,
                        name: r.get(2)?,
                        start_date: r.get(3)?,
                        end_date: r.get(4)?,
                        limit_amount: r.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        }
        None => Vec::new(),
    };
    let selected = match period_id {
        Some(id) => Some(
            periods
                .iter()
                .find(|p| p.id == id)
                .cloned()
                .ok_or_else(|| AppError::not_found("지원기간을 찾을 수 없습니다."))?,
        ),
        None => None,
    };
    let ranges: Vec<(i64, String, String)> = periods
        .iter()
        .map(|p| (p.seq, p.start_date.clone(), p.end_date.clone()))
        .collect();

    // ── 작업공간 (언제나 시작 · 끝 · id 차례)
    let mut st = conn.prepare(
        "SELECT id, name, start_date, end_date FROM workspace
          WHERE year_id = ?1 ORDER BY start_date, end_date, id",
    )?;
    let all_ws: Vec<(Ws, Option<i64>)> = st
        .query_map(params![year_id], |r| {
            Ok(Ws {
                id: r.get(0)?,
                name: r.get(1)?,
                start: r.get(2)?,
                end: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .map(|w| {
            let seq = support::pick_period_seq(&ranges, &w.start, &w.end);
            (w, seq)
        })
        .collect();
    drop(st);

    let in_range = |seq: Option<i64>| match &selected {
        Some(p) => seq == Some(p.seq),
        None => true,
    };
    let mut columns = Vec::new();
    let mut stale = Vec::new();
    for (w, seq) in &all_ws {
        if !in_range(*seq) {
            continue;
        }
        let state = repo::settle::status(conn, w.id)?.state;
        if state != "FRESH" {
            stale.push(w.name.clone());
        }
        columns.push(LedgerColumn {
            workspace_id: w.id,
            name: w.name.clone(),
            start_date: w.start.clone(),
            end_date: w.end.clone(),
            state,
        });
    }
    let col_of: HashMap<i64, usize> = columns
        .iter()
        .enumerate()
        .map(|(i, c)| (c.workspace_id, i))
        .collect();

    // ── 사용액: (작업공간, 학생) → 금액. 학년도 전체를 읽는다 (이월 계산에 앞선 기간이 필요)
    let usage = usage_by_ws(conn, year_id, code)?;

    // ── 학생별 예외 한도: (학생, 기간id 또는 0) → (금액, 무제한)
    let mut st = conn.prepare(
        "SELECT student_id, IFNULL(period_id, 0), amount, unlimited
           FROM support_grant WHERE year_id = ?1 AND program = ?2",
    )?;
    let grants: HashMap<(i64, i64), (i64, bool)> = st
        .query_map(params![year_id, code], |r| {
            Ok((
                (r.get::<_, i64>(0)?, r.get::<_, i64>(1)?),
                (r.get::<_, i64>(2)?, r.get::<_, i64>(3)? == 1),
            ))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    drop(st);

    // ── 학생: 지원대상자이거나 범위 안에 사용 기록이 있는 학생
    let mut st = conn.prepare(
        "SELECT s.id, s.grade, s.class_no, s.student_no, s.name,
                EXISTS (SELECT 1 FROM support_eligibility e
                         WHERE e.year_id = s.year_id AND e.student_id = s.id AND e.program = ?2)
           FROM student s
          WHERE s.year_id = ?1
          ORDER BY s.grade, s.class_sort, s.class_no, s.student_no",
    )?;
    let students = st
        .query_map(params![year_id, code], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, bool>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(st);

    let mut rows = Vec::new();
    for (sid, grade, class_no, student_no, name, eligible) in students {
        let mut used = vec![0i64; columns.len()];
        for ((ws, s), amount) in &usage {
            if *s == sid {
                if let Some(&i) = col_of.get(ws) {
                    used[i] += amount;
                }
            }
        }
        let total: i64 = used.iter().sum();
        if !eligible && total == 0 {
            continue;
        }

        let unlimited = grants.get(&(sid, 0)).map(|g| g.1).unwrap_or(false);
        let limit = if unlimited {
            None
        } else {
            let annual = grants.get(&(sid, 0)).map(|g| g.0).unwrap_or(annual_limit);
            Some(match &selected {
                None => annual,
                Some(p) => {
                    // 앞선 기간 사용액 · 기간 밖 앞선 작업공간 사용액
                    let mut period_used: HashMap<i64, i64> = HashMap::new();
                    let mut outside_before = 0i64;
                    for (w, seq) in &all_ws {
                        let amount = usage.get(&(w.id, sid)).copied().unwrap_or(0);
                        match seq {
                            Some(k) if *k < p.seq => *period_used.entry(*k).or_insert(0) += amount,
                            None if w.start.as_str() < p.start_date.as_str() => {
                                outside_before += amount
                            }
                            _ => {}
                        }
                    }
                    let prow: Vec<PeriodRow> = periods
                        .iter()
                        .map(|q| PeriodRow {
                            seq: q.seq,
                            limit: grants.get(&(sid, q.id)).map(|g| g.0).unwrap_or(q.limit_amount),
                            used: period_used.get(&q.seq).copied().unwrap_or(0),
                        })
                        .collect();
                    support::availability(annual, carryover, &prow, Some(p.seq), 0, outside_before)
                        .available
                }
            })
        };
        rows.push(LedgerRow {
            student_id: sid,
            grade,
            class_no,
            student_no,
            name,
            eligible,
            usage: used,
            total,
            limit,
            remaining: limit.map(|l| l - total),
            unlimited,
        });
    }

    Ok(Ledger {
        program: code.to_string(),
        program_label: program_label(program).to_string(),
        has_policy: policy.is_some(),
        carryover,
        period_id,
        period_name: selected
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "학년도 전체".to_string()),
        periods,
        columns,
        rows,
        stale,
    })
}

fn usage_by_ws(conn: &Connection, year_id: i64, fund: &str) -> AppResult<HashMap<(i64, i64), i64>> {
    let mut st = conn.prepare(
        "SELECT s.workspace_id, a.student_id, SUM(a.amount)
           FROM settlement_alloc a
           JOIN settlement s ON s.id = a.settlement_id AND s.is_latest = 1
           JOIN workspace  w ON w.id = s.workspace_id
          WHERE w.year_id = ?1 AND a.fund = ?2
          GROUP BY s.workspace_id, a.student_id",
    )?;
    let rows = st
        .query_map(params![year_id, fund], |r| {
            Ok(((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?), r.get::<_, i64>(2)?))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(rows)
}

/// 상세 사용내역 — 대장에 나오는 학생 · 작업공간의 부서 × 항목 줄.
/// `student_id`를 주면 그 학생만.
pub fn lines(
    conn: &Connection,
    year_id: i64,
    program: Program,
    period_id: Option<i64>,
    student_id: Option<i64>,
) -> AppResult<Vec<LedgerLine>> {
    let l = ledger(conn, year_id, program, period_id)?;
    lines_of(conn, year_id, &l, student_id)
}

fn lines_of(
    conn: &Connection,
    year_id: i64,
    l: &Ledger,
    student_id: Option<i64>,
) -> AppResult<Vec<LedgerLine>> {
    let items = repo::cost_items(conn)?;
    let item_name: HashMap<&str, &str> =
        items.iter().map(|i| (i.code.as_str(), i.name.as_str())).collect();
    let item_order: HashMap<&str, i64> =
        items.iter().map(|i| (i.code.as_str(), i.sort_order)).collect();
    let ws_order: HashMap<i64, usize> = l
        .columns
        .iter()
        .enumerate()
        .map(|(i, c)| (c.workspace_id, i))
        .collect();
    let row_order: HashMap<i64, usize> = l
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| student_id.map_or(true, |s| s == r.student_id))
        .map(|(i, r)| (r.student_id, i))
        .collect();

    let mut st = conn.prepare(
        "SELECT a.student_id, s.workspace_id, d.name, d.class_name, a.item_code, SUM(a.amount)
           FROM settlement_alloc a
           JOIN settlement s ON s.id = a.settlement_id AND s.is_latest = 1
           JOIN workspace  w ON w.id = s.workspace_id
           JOIN department d ON d.id = a.department_id
          WHERE w.year_id = ?1 AND a.fund = ?2
          GROUP BY a.student_id, s.workspace_id, a.department_id, a.item_code",
    )?;
    let raw = st
        .query_map(params![year_id, l.program], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                repo::enrollment::dept_label(&r.get::<_, String>(2)?, &r.get::<_, String>(3)?),
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut out: Vec<LedgerLine> = raw
        .into_iter()
        .filter_map(|(sid, ws, dept, item, amount)| {
            let ri = *row_order.get(&sid)?;
            let wi = *ws_order.get(&ws)?;
            let r = &l.rows[ri];
            Some(LedgerLine {
                student_id: sid,
                grade: r.grade,
                class_no: r.class_no.clone(),
                student_no: r.student_no,
                name: r.name.clone(),
                workspace_id: ws,
                workspace_name: l.columns[wi].name.clone(),
                dept_label: dept,
                item_name: item_name.get(item.as_str()).unwrap_or(&item.as_str()).to_string(),
                item_code: item,
                amount,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        (row_order[&a.student_id], ws_order[&a.workspace_id], &a.dept_label)
            .cmp(&(row_order[&b.student_id], ws_order[&b.workspace_id], &b.dept_label))
            .then_with(|| {
                let oa = item_order.get(a.item_code.as_str()).copied().unwrap_or(i64::MAX);
                let ob = item_order.get(b.item_code.as_str()).copied().unwrap_or(i64::MAX);
                oa.cmp(&ob)
            })
    });
    Ok(out)
}

/// 학생 한 명 — 대장 줄 + 작업공간별 흐름 + 부서 × 항목 줄.
pub fn student(
    conn: &Connection,
    year_id: i64,
    program: Program,
    period_id: Option<i64>,
    student_id: i64,
) -> AppResult<LedgerStudent> {
    let l = ledger(conn, year_id, program, period_id)?;
    let row = l
        .rows
        .iter()
        .find(|r| r.student_id == student_id)
        .cloned()
        .ok_or_else(|| AppError::not_found("대장에 없는 학생입니다."))?;
    let mut cum = 0i64;
    let flows = l
        .columns
        .iter()
        .zip(&row.usage)
        .map(|(c, &used)| {
            let before = cum;
            cum += used;
            LedgerFlow {
                workspace_id: c.workspace_id,
                workspace_name: c.name.clone(),
                before,
                used,
                cumulative: cum,
                remaining: row.limit.map(|lim| lim - cum),
            }
        })
        .collect();
    let lines = lines_of(conn, year_id, &l, Some(student_id))?;
    Ok(LedgerStudent { row, flows, lines })
}
