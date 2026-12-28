//! 수강 변동 안내 명령 (v0.1.16).

use tauri::State;

use crate::db::Db;
use crate::error::AppResult;
use crate::repo::notice::{self, NoticeDetail, NoticeView};

#[tauri::command]
pub fn notice_list(db: State<'_, Db>, workspace_id: i64) -> AppResult<NoticeView> {
    db.read(|c| notice::list(c, workspace_id))
}

/// 문자 작성용 — 고른 기록의 학생·부서·연락처를 원본에서 읽는다.
#[tauri::command]
pub fn notice_compose(db: State<'_, Db>, ids: Vec<i64>) -> AppResult<Vec<NoticeDetail>> {
    db.read(|c| notice::compose(c, &ids))
}

#[tauri::command]
pub fn notice_latest(db: State<'_, Db>, enrollment_id: i64) -> AppResult<Option<i64>> {
    db.read(|c| notice::latest_of(c, enrollment_id))
}

/// `status`: `PENDING` | `DONE` | `SKIP`
#[tauri::command]
pub fn notice_set_status(db: State<'_, Db>, ids: Vec<i64>, status: String) -> AppResult<usize> {
    db.write(|c| notice::set_status(c, &ids, &status))
}
