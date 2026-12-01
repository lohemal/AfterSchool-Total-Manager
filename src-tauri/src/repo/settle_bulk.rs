//! 정산 데이터 일괄 생성 (v0.1.13).
//!
//! **새 엔진이 아니다.** 한 작업공간에 쓰는 `settle::generate` 를 고른 작업공간마다
//! 차례대로 부른다.
//!
//! ## 차례 — 기간 순, 하나씩
//!
//! 앞 작업공간의 지원금 사용액이 뒤 작업공간의 가용액 · 이월을 정한다
//! (`settle::prior_usage`). 그래서 언제나 (시작일, 종료일, id) 차례로, 하나씩 만든다.
//! 이름 문자열로 차례를 짐작하지 않는다.
//!
//! ## 작업공간마다 트랜잭션 하나
//!
//! 정산 하나하나가 독립된 업무 결과다. 5월에서 실패해도 앞서 만든 3·4월 정산은
//! 남기고, 거기서 멈춘다. 다시 열면 상태를 새로 읽어 최신이 된 곳은 건너뛴다 —
//! 이어하기 상태를 따로 저장하지 않는다.
//!
//! ## 앞 정산이 바뀌어 낡음이 된 곳
//!
//! 앞 작업공간을 다시 만들면 뒤에서 '최신'이던 정산이 '선행 정산 변경'으로 낡는다.
//! 사람이 고르지 않았어도 **처음에 최신이었던 곳이 이번 실행 때문에 낡았다면** 함께
//! 다시 만든다. 그러지 않으면 뒤 작업공간이 옛 사용액 위에 계산된 채로 남는다.

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::repo;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkTarget {
    pub workspace_id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    /// FRESH | STALE_* | NONE
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkResult {
    pub workspace_id: i64,
    pub name: String,
    /// DONE | CASCADE(앞 정산 변경으로 함께 다시 만듦) | FAILED | NOT_RUN (고르지 않은 최신은 싣지 않는다)
    pub outcome: String,
    pub message: String,
}

/// 학년도의 작업공간(또는 그 가운데 `only`)을 기간 순으로, 지금 정산 상태와 함께.
pub fn targets(conn: &Connection, year_id: i64, only: Option<&[i64]>) -> AppResult<Vec<BulkTarget>> {
    let mut st = conn.prepare(
        "SELECT id, name, start_date, end_date FROM workspace
          WHERE year_id = ?1 ORDER BY start_date, end_date, id",
    )?;
    let rows: Vec<(i64, String, String, String)> = st
        .query_map(params![year_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    drop(st);
    let mut out = Vec::new();
    for (id, name, s, e) in rows {
        if let Some(only) = only {
            if !only.contains(&id) {
                continue;
            }
        }
        out.push(BulkTarget {
            workspace_id: id,
            name,
            start_date: s,
            end_date: e,
            state: repo::settle::status(conn, id)?.state,
        });
    }
    Ok(out)
}

/// 고른 작업공간을 기간 순으로 하나씩 정산한다. 처음 실패한 곳에서 멈춘다.
pub fn run(db: &Db, year_id: i64, selected: &[i64]) -> AppResult<Vec<BulkResult>> {
    let all = db.read(|c| targets(c, year_id, None))?;
    for id in selected {
        if !all.iter().any(|t| t.workspace_id == *id) {
            return Err(AppError::invalid("다른 학년도의 작업공간은 함께 정산할 수 없습니다."));
        }
    }
    let mut out = Vec::new();
    let mut stopped = false;
    for t in &all {
        let picked = selected.contains(&t.workspace_id);
        if stopped {
            if picked {
                out.push(result(t, "NOT_RUN", "앞에서 실패해 처리하지 않았습니다."));
            }
            continue;
        }
        let now = db.read(|c| repo::settle::status(c, t.workspace_id))?.state;
        let cascade = !picked && t.state == "FRESH" && now != "FRESH";
        if !picked && !cascade {
            continue;
        }
        match db.write(|c| repo::settle::generate(c, t.workspace_id)) {
            Ok(_) => out.push(result(
                t,
                if picked { "DONE" } else { "CASCADE" },
                if picked { "" } else { "앞 작업공간 정산이 바뀌어 함께 다시 만들었습니다." },
            )),
            Err(e) => {
                let msg = match &e.detail {
                    Some(d) => format!("{} ({d})", e.message),
                    None => e.message.clone(),
                };
                out.push(result(t, "FAILED", &msg));
                stopped = true;
            }
        }
    }
    Ok(out)
}

fn result(t: &BulkTarget, outcome: &str, message: &str) -> BulkResult {
    BulkResult {
        workspace_id: t.workspace_id,
        name: t.name.clone(),
        outcome: outcome.into(),
        message: message.into(),
    }
}

#[cfg(test)]
#[path = "v013_flow_tests.rs"]
mod tests;
