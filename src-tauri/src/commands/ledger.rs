//! 지원금 사용 대장 명령 (v0.1.13). 읽기만 한다.

use tauri::State;

use crate::db::Db;
use crate::error::AppResult;
use crate::excel::{self, ExportResult};
use crate::repo;
use crate::repo::ledger::{Ledger, LedgerStudent};

#[tauri::command]
pub fn ledger_view(
    db: State<'_, Db>,
    year_id: i64,
    program: String,
    period_id: Option<i64>,
) -> AppResult<Ledger> {
    let p = repo::ledger::parse_program(&program)?;
    db.read(|c| repo::ledger::ledger(c, year_id, p, period_id))
}

#[tauri::command]
pub fn ledger_student(
    db: State<'_, Db>,
    year_id: i64,
    program: String,
    period_id: Option<i64>,
    student_id: i64,
) -> AppResult<LedgerStudent> {
    let p = repo::ledger::parse_program(&program)?;
    db.read(|c| repo::ledger::student(c, year_id, p, period_id, student_id))
}

/// 학생별 사용 현황 Excel.
#[tauri::command]
pub fn ledger_summary_export(
    db: State<'_, Db>,
    year_id: i64,
    program: String,
    period_id: Option<i64>,
) -> AppResult<ExportResult> {
    let p = repo::ledger::parse_program(&program)?;
    let dir = db.export_dir();
    db.read(|c| excel::ledger::export_summary(c, year_id, p, period_id, &dir))
}

/// 상세 사용내역 Excel. `student_id`를 주면 그 학생만.
#[tauri::command]
pub fn ledger_detail_export(
    db: State<'_, Db>,
    year_id: i64,
    program: String,
    period_id: Option<i64>,
    student_id: Option<i64>,
) -> AppResult<ExportResult> {
    let p = repo::ledger::parse_program(&program)?;
    let dir = db.export_dir();
    db.read(|c| excel::ledger::export_detail(c, year_id, p, period_id, student_id, &dir))
}
