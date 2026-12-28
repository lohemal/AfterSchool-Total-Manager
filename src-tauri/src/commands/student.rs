//! 학생정보 명령.

use tauri::State;

use crate::db::Db;
use crate::error::AppResult;
use crate::model::{Student, StudentFilter, StudentInput};
use crate::repo::student::{self, ContactInput};

#[tauri::command]
pub fn student_list(
    db: State<'_, Db>,
    year_id: i64,
    filter: StudentFilter,
) -> AppResult<Vec<Student>> {
    db.read(|c| student::list(c, year_id, &filter))
}

#[tauri::command]
pub fn student_create(
    db: State<'_, Db>,
    year_id: i64,
    input: StudentInput,
    contact: Option<ContactInput>,
) -> AppResult<i64> {
    db.write(|c| {
        let id = student::create(c, year_id, &input)?;
        if let Some(k) = &contact {
            student::contact_set(c, id, &k.phone, &k.phone2)?;
        }
        Ok(id)
    })
}

/// `contact` 가 없으면 저장된 연락처를 그대로 둔다.
#[tauri::command]
pub fn student_update(
    db: State<'_, Db>,
    id: i64,
    input: StudentInput,
    contact: Option<ContactInput>,
) -> AppResult<()> {
    db.write(|c| {
        student::update(c, id, &input)?;
        if let Some(k) = &contact {
            student::contact_set(c, id, &k.phone, &k.phone2)?;
        }
        Ok(())
    })
}

#[tauri::command]
pub fn student_delete(db: State<'_, Db>, ids: Vec<i64>) -> AppResult<usize> {
    db.write(|c| student::delete_many(c, &ids))
}

/// 전교생을 모두 지운다. **삭제 직전에 자동백업을 남긴다** (요구사항 §7).
#[tauri::command]
pub fn student_delete_all(
    db: State<'_, Db>,
    year_id: i64,
) -> AppResult<crate::commands::system::BulkDeleteResult> {
    let backup = crate::commands::system::guard_bulk_delete(&db, "학생정보 전체")?;
    let deleted = db.write(|c| student::delete_all(c, year_id))?;
    Ok(crate::commands::system::BulkDeleteResult {
        deleted: deleted as i64,
        backup,
    })
}

// ─────────────────────────────────────────────── 전출 (v0.1.8)

/// 전출 처리 전 확인 — 무엇이 걸려 있는지만 알려 준다. 아무것도 고치지 않는다.
#[tauri::command]
pub fn student_transfer_check(
    db: State<'_, Db>,
    id: i64,
    date: Option<String>,
) -> AppResult<crate::model::TransferCheck> {
    db.read(|c| crate::repo::student::transfer_check(c, id, date.as_deref()))
}

/// 전출일을 지정·수정한다. `date` 가 없으면 전출 정보를 지워 재학으로 되돌린다.
#[tauri::command]
pub fn student_transfer_set(
    db: State<'_, Db>,
    id: i64,
    date: Option<String>,
) -> AppResult<()> {
    db.write(|c| crate::repo::student::transfer_set(c, id, date.as_deref()))
}
