//! 대시보드 명령. 읽기만 한다.

use tauri::State;

use crate::db::Db;
use crate::error::AppResult;
use crate::excel::dashboard::DashFilter;
use crate::excel::{self, ExportResult};
use crate::repo::dashboard::{self, DashCompare, DashDeptDetail};

/// `compare_ids` 를 비우면(null) 날짜상 바로 앞 작업공간과 견준다. 빈 목록이면
/// 견주지 않고 현재 작업공간만 준다.
#[tauri::command]
pub fn dashboard_compare(
    db: State<'_, Db>,
    workspace_id: i64,
    compare_ids: Option<Vec<i64>>,
) -> AppResult<DashCompare> {
    db.read(|c| dashboard::compare(c, workspace_id, compare_ids.as_deref()))
}

#[tauri::command]
pub fn dashboard_dept_detail(
    db: State<'_, Db>,
    workspace_id: i64,
    compare_ids: Vec<i64>,
    key: i64,
) -> AppResult<DashDeptDetail> {
    db.read(|c| dashboard::dept_detail(c, workspace_id, &compare_ids, key))
}

/// `filter` 를 비우면 전체 부서. `with_students` 일 때만 학생 명단이 들어간다.
#[tauri::command]
pub fn dashboard_export(
    db: State<'_, Db>,
    workspace_id: i64,
    compare_ids: Vec<i64>,
    with_students: bool,
    filter: Option<DashFilter>,
) -> AppResult<ExportResult> {
    let dir = db.export_dir();
    db.read(|c| {
        excel::dashboard::export(c, workspace_id, &compare_ids, with_students, filter.as_ref(), &dir)
    })
}
