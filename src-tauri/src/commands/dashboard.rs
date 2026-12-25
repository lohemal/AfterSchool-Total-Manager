//! 대시보드 명령. 읽기만 한다.

use tauri::State;

use crate::db::Db;
use crate::error::AppResult;
use crate::repo::dashboard::{self, DashCompare, DashDeptDetail};

/// `compare_id` 를 비우면 같은 학년도의 날짜상 바로 앞 작업공간과 견준다.
#[tauri::command]
pub fn dashboard_compare(
    db: State<'_, Db>,
    workspace_id: i64,
    compare_id: Option<i64>,
) -> AppResult<DashCompare> {
    db.read(|c| dashboard::compare(c, workspace_id, compare_id))
}

#[tauri::command]
pub fn dashboard_dept_detail(
    db: State<'_, Db>,
    workspace_id: i64,
    compare_id: i64,
    previous_department_id: Option<i64>,
    current_department_id: Option<i64>,
) -> AppResult<DashDeptDetail> {
    db.read(|c| {
        dashboard::dept_detail(
            c,
            workspace_id,
            compare_id,
            previous_department_id,
            current_department_id,
        )
    })
}
