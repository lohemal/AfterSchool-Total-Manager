//! 부서정보 명령.

use tauri::State;

use crate::db::Db;
use crate::error::AppResult;
use crate::model::{Department, DepartmentInput};
use crate::repo::department;

#[tauri::command]
pub fn department_list(
    db: State<'_, Db>,
    workspace_id: i64,
    query: Option<String>,
) -> AppResult<Vec<Department>> {
    db.read(|c| department::list(c, workspace_id, query.as_deref()))
}

#[tauri::command]
pub fn department_create(
    db: State<'_, Db>,
    workspace_id: i64,
    input: DepartmentInput,
) -> AppResult<i64> {
    db.write(|c| department::create(c, workspace_id, &input))
}

#[tauri::command]
pub fn department_update(db: State<'_, Db>, id: i64, input: DepartmentInput) -> AppResult<()> {
    db.write(|c| department::update(c, id, &input))
}

#[tauri::command]
pub fn department_delete(db: State<'_, Db>, ids: Vec<i64>) -> AppResult<usize> {
    db.write(|c| department::delete_many(c, &ids))
}

/// 이 작업공간의 부서를 모두 지운다. 수강 자료도 함께 사라지므로
/// **삭제 직전에 자동백업을 남긴다.**
#[tauri::command]
pub fn department_delete_all(
    db: State<'_, Db>,
    workspace_id: i64,
) -> AppResult<crate::commands::system::BulkDeleteResult> {
    let backup = crate::commands::system::guard_bulk_delete(&db, "부서정보 전체")?;
    let deleted = db.write(|c| department::delete_all(c, workspace_id))?;
    Ok(crate::commands::system::BulkDeleteResult {
        deleted: deleted as i64,
        backup,
    })
}

// ─────────────────────────────────────────────── 부서별 수강현황 (v0.1.7)

/// 한 작업공간의 수강현황 한 벌 — 요약 · 반별 · 학년별 · 요일별.
#[tauri::command]
pub fn capacity_stats(
    db: State<'_, Db>,
    workspace_id: i64,
) -> AppResult<crate::model::CapacityStats> {
    db.read(|c| crate::repo::capacity::stats(c, workspace_id))
}

/// 수강 가능 부서 찾기. **읽기 전용이다** — 수강을 만들지도 고치지도 않는다.
#[tauri::command]
pub fn capacity_find_seats(
    db: State<'_, Db>,
    workspace_id: i64,
    query: crate::model::SeatQuery,
) -> AppResult<crate::model::SeatResult> {
    db.read(|c| crate::repo::capacity::find_seats(c, workspace_id, &query))
}

/// 통계 Excel. **화면 필터와 무관하게 작업공간 전체**를 낸다 — 공식 통계에서
/// 일부 반이 조용히 빠지면 결재 자료가 틀린다.
#[tauri::command]
pub fn capacity_export(
    db: State<'_, Db>,
    workspace_id: i64,
) -> AppResult<crate::excel::ExportResult> {
    let dir = db.export_dir();
    db.read(|c| {
        let ws = crate::repo::year::get_workspace(c, workspace_id)?;
        let year = crate::repo::year::get_year(c, ws.year_id)?;
        let scope = [year.name.as_str(), ws.name.as_str()];
        crate::excel::export_capacity(c, workspace_id, &scope, &dir)
    })
}

// ─────────────────────────────────────────────── 맞춤형 강사료 (v0.1.8)

#[tauri::command]
pub fn custom_fee_report(
    db: State<'_, Db>,
    workspace_id: i64,
    include_all: bool,
) -> AppResult<crate::model::CustomFeeReport> {
    db.read(|c| crate::repo::custom_fee::report(c, workspace_id, include_all))
}

#[tauri::command]
pub fn custom_closure_add(
    db: State<'_, Db>,
    workspace_id: i64,
    date: String,
    reason: String,
) -> AppResult<()> {
    db.write(|c| crate::repo::custom_fee::closure_add(c, workspace_id, &date, &reason))
}

#[tauri::command]
pub fn custom_closure_delete(db: State<'_, Db>, id: i64) -> AppResult<()> {
    db.write(|c| crate::repo::custom_fee::closure_delete(c, id))
}

/// 한 날짜의 차시를 정한다. 0이면 휴강, 예정 요일이 아니면 보강이 된다.
#[tauri::command]
pub fn custom_session_set(
    db: State<'_, Db>,
    department_id: i64,
    date: String,
    sessions: i64,
    reason: String,
) -> AppResult<()> {
    db.write(|c| {
        crate::repo::custom_fee::session_set(c, department_id, &date, sessions, &reason)
    })
}

/// 조정을 지워 기본 규칙으로 되돌린다.
#[tauri::command]
pub fn custom_session_clear(
    db: State<'_, Db>,
    department_id: i64,
    date: String,
) -> AppResult<()> {
    db.write(|c| crate::repo::custom_fee::session_clear(c, department_id, &date))
}

#[tauri::command]
pub fn custom_rate_set(db: State<'_, Db>, year_id: i64, rate: i64) -> AppResult<()> {
    db.write(|c| crate::repo::custom_fee::rate_set(c, year_id, rate))
}

/// 맞춤형 강사료 Excel. **화면 필터와 무관하게 작업공간 전체**를 낸다.
#[tauri::command]
pub fn custom_fee_export(
    db: State<'_, Db>,
    workspace_id: i64,
) -> AppResult<crate::excel::ExportResult> {
    let dir = db.export_dir();
    db.read(|c| crate::excel::export_custom_fee(c, workspace_id, &dir))
}

// ─────────────────────────────────────────────── 수강료 자동 계산 (v0.1.15)

use crate::repo::fee_rule;

/// 부서와 계산 방법을 한 트랜잭션으로 저장한다. `id` 가 없으면 새로 만든다.
#[tauri::command]
pub fn department_save(
    db: State<'_, Db>,
    workspace_id: i64,
    id: Option<i64>,
    input: DepartmentInput,
    setting: Option<fee_rule::FeeSetting>,
) -> AppResult<i64> {
    db.write(|c| fee_rule::save_department(c, workspace_id, id, &input, setting.as_ref()))
}

#[tauri::command]
pub fn fee_rule_get(db: State<'_, Db>, department_id: i64) -> AppResult<fee_rule::FeeSetting> {
    db.read(|c| fee_rule::get(c, department_id))
}

/// 저장하기 전의 계산. 아무것도 쓰지 않는다.
#[tauri::command]
pub fn fee_rule_draft(
    db: State<'_, Db>,
    workspace_id: i64,
    draft: fee_rule::FeeDraft,
) -> AppResult<fee_rule::DeptCalc> {
    db.read(|c| fee_rule::draft(c, workspace_id, &draft))
}

#[tauri::command]
pub fn fee_calc_preview(db: State<'_, Db>, workspace_id: i64) -> AppResult<fee_rule::FeeCalcReport> {
    db.read(|c| fee_rule::preview(c, workspace_id))
}

#[tauri::command]
pub fn fee_calc_apply(
    db: State<'_, Db>,
    workspace_id: i64,
    picks: Vec<fee_rule::FeeCalcPick>,
) -> AppResult<fee_rule::FeeCalcResult> {
    db.write(|c| fee_rule::apply(c, workspace_id, &picks))
}

#[tauri::command]
pub fn fee_rule_import_preview(
    db: State<'_, Db>,
    workspace_id: i64,
    source_id: Option<i64>,
) -> AppResult<fee_rule::ImportPreview> {
    db.read(|c| fee_rule::import_preview(c, workspace_id, source_id))
}

#[tauri::command]
pub fn fee_rule_import(
    db: State<'_, Db>,
    workspace_id: i64,
    source_id: i64,
    department_ids: Vec<i64>,
) -> AppResult<i64> {
    db.write(|c| fee_rule::import(c, workspace_id, source_id, &department_ids))
}
