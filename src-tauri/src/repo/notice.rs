//! 수강 변동 안내 (v0.1.16).
//!
//! 운영 중 실제로 일어난 수강 추가·취소 하나가 한 줄이다. 추가징수·환불 기록과는
//! 무관하다 — 금액이 그대로여도 강사에게는 알려야 하기 때문이다.
//!
//! 줄은 수강을 바꾸는 **그 트랜잭션 안에서만** 만든다. 수강 변경이 되돌아가면 안내
//! 기록도 함께 사라진다. 여기의 어떤 함수도 금액·정산을 건드리지 않는다.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::repo::enrollment::dept_label;

pub const ADD: &str = "ADD";
pub const CANCEL: &str = "CANCEL";

/// `src/lib/feature.ts` 의 같은 열쇠.
const FEATURE: &str = "feature.enroll_notice";
/// 저장된 적이 없을 때 켜져 있는가. `feature.ts` 의 `DEFAULT_ON.enrollNotice` 와 같아야 한다.
const DEFAULT_ON: bool = false;

/// 뒤에 다른 변동이 있거나 지금 수강 상태와 맞지 않는 기록.
///
/// 저장하지 않고 볼 때마다 셈한다. `enrollment_id` 는 명단을 통째로 지우면 다시
/// 쓰일 수 있어 (작업공간, 학생, 부서)로 견준다.
const CHANGED: &str = "(EXISTS (SELECT 1 FROM enroll_notice x
             WHERE x.workspace_id = n.workspace_id AND x.student_id = n.student_id
               AND x.department_id = n.department_id AND x.id > n.id)
  OR (n.kind = 'ADD') <> EXISTS (SELECT 1 FROM enrollment e
             WHERE e.workspace_id = n.workspace_id AND e.student_id = n.student_id
               AND e.department_id = n.department_id AND e.status = 'ACTIVE'))";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeRow {
    pub id: i64,
    pub kind: String,
    pub at: String,
    pub status: String,
    /// 사람이 완료로 처리한 시각. 실제 전송 시각이 아니다
    pub done_at: Option<String>,
    pub changed: bool,
    pub department_id: i64,
    pub dept_label: String,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherPending {
    pub workspace_id: i64,
    pub name: String,
    pub pending: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeView {
    /// 연락처는 싣지 않는다 — 문자를 쓸 때만 [`compose`] 로 읽는다
    pub rows: Vec<NoticeRow>,
    /// 같은 학년도의 다른 작업공간에 남은 미안내
    pub others: Vec<OtherPending>,
}

/// 문자 한 건을 쓰는 데 필요한 원본 값.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeDetail {
    pub id: i64,
    pub kind: String,
    pub at: String,
    pub status: String,
    pub done_at: Option<String>,
    pub changed: bool,
    pub workspace_id: i64,
    pub workspace_name: String,
    pub start_date: String,
    pub end_date: String,
    pub department_id: i64,
    pub dept_name: String,
    pub dept_class_name: String,
    pub teacher: String,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    pub phone: String,
    pub phone2: String,
}

// ─────────────────────────────────────────────── 기록

/// 새로 생긴 변동의 첫 상태. 기능을 숨긴 동안에는 `HELD` 로 따로 둔다 — 다시 켰을 때
/// 놓치지도, 미안내로 쏟아지지도 않게.
fn first_status(conn: &Connection) -> AppResult<&'static str> {
    let on = crate::repo::setting::get(conn, FEATURE)?.map_or(DEFAULT_ON, |v| v != "0");
    Ok(if on { "PENDING" } else { "HELD" })
}

/// 수강 한 건의 추가·취소를 적는다. 수강을 바꾼 트랜잭션 안에서 부른다.
pub fn record(conn: &Connection, enrollment_id: i64, kind: &str) -> AppResult<()> {
    let n = conn.execute(
        "INSERT INTO enroll_notice
                (workspace_id, student_id, department_id, enrollment_id, kind, status)
         SELECT workspace_id, student_id, department_id, id, ?2, ?3
           FROM enrollment WHERE id = ?1",
        params![enrollment_id, kind, first_status(conn)?],
    )?;
    if n != 1 {
        return Err(AppError::not_found("수강 자료를 찾지 못했습니다."));
    }
    Ok(())
}

/// Excel 업로드 직전의 가장 큰 수강 번호. 새 줄은 늘 이보다 큰 번호를 받는다.
pub fn last_enrollment_id(conn: &Connection) -> AppResult<i64> {
    Ok(conn.query_row("SELECT COALESCE(MAX(id), 0) FROM enrollment", [], |r| r.get(0))?)
}

/// `after` 뒤에 이 작업공간에 생긴 수강을 모두 '추가'로 적는다.
pub fn record_added_since(conn: &Connection, workspace_id: i64, after: i64) -> AppResult<usize> {
    Ok(conn.execute(
        "INSERT INTO enroll_notice
                (workspace_id, student_id, department_id, enrollment_id, kind, status)
         SELECT workspace_id, student_id, department_id, id, 'ADD', ?3
           FROM enrollment
          WHERE workspace_id = ?1 AND id > ?2 AND status = 'ACTIVE'
          ORDER BY id",
        params![workspace_id, after, first_status(conn)?],
    )?)
}

// ─────────────────────────────────────────────── 조회

pub fn list(conn: &Connection, workspace_id: i64) -> AppResult<NoticeView> {
    let mut st = conn.prepare(&format!(
        "SELECT n.id, n.kind, n.at, n.status, n.done_at, {CHANGED},
                d.id, d.name, d.class_name, s.grade, s.class_no, s.student_no, s.name
           FROM enroll_notice n
           JOIN student s    ON s.id = n.student_id
           JOIN department d ON d.id = n.department_id
          WHERE n.workspace_id = ?1
          ORDER BY n.at DESC, n.id DESC"
    ))?;
    let rows = st
        .query_map(params![workspace_id], |r| {
            Ok(NoticeRow {
                id: r.get(0)?,
                kind: r.get(1)?,
                at: r.get(2)?,
                status: r.get(3)?,
                done_at: r.get(4)?,
                changed: r.get(5)?,
                department_id: r.get(6)?,
                dept_label: dept_label(&r.get::<_, String>(7)?, &r.get::<_, String>(8)?),
                grade: r.get(9)?,
                class_no: r.get(10)?,
                student_no: r.get(11)?,
                name: r.get(12)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut st = conn.prepare(
        "SELECT w.id, w.name, COUNT(*)
           FROM enroll_notice n JOIN workspace w ON w.id = n.workspace_id
          WHERE n.status = 'PENDING' AND w.id <> ?1
            AND w.year_id = (SELECT year_id FROM workspace WHERE id = ?1)
          GROUP BY w.id ORDER BY w.start_date, w.id",
    )?;
    let others = st
        .query_map(params![workspace_id], |r| {
            Ok(OtherPending {
                workspace_id: r.get(0)?,
                name: r.get(1)?,
                pending: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(NoticeView { rows, others })
}

/// 고른 기록의 문자 재료. 학생·부서·연락처는 지금 원본에서 읽는다.
pub fn compose(conn: &Connection, ids: &[i64]) -> AppResult<Vec<NoticeDetail>> {
    let mut st = conn.prepare(&format!(
        "SELECT n.id, n.kind, n.at, n.status, n.done_at, {CHANGED},
                w.id, w.name, w.start_date, w.end_date,
                d.id, d.name, d.class_name, d.teacher,
                s.grade, s.class_no, s.student_no, s.name, s.phone, s.phone2
           FROM enroll_notice n
           JOIN workspace w  ON w.id = n.workspace_id
           JOIN student s    ON s.id = n.student_id
           JOIN department d ON d.id = n.department_id
          WHERE n.id IN (SELECT value FROM json_each(?1))
          ORDER BY d.name, d.class_name, s.grade, s.class_sort, s.class_no, s.student_no, n.id"
    ))?;
    let rows = st
        .query_map(params![id_json(ids)], |r| {
            Ok(NoticeDetail {
                id: r.get(0)?,
                kind: r.get(1)?,
                at: r.get(2)?,
                status: r.get(3)?,
                done_at: r.get(4)?,
                changed: r.get(5)?,
                workspace_id: r.get(6)?,
                workspace_name: r.get(7)?,
                start_date: r.get(8)?,
                end_date: r.get(9)?,
                department_id: r.get(10)?,
                dept_name: r.get(11)?,
                dept_class_name: r.get(12)?,
                teacher: r.get(13)?,
                grade: r.get(14)?,
                class_no: r.get(15)?,
                student_no: r.get(16)?,
                name: r.get(17)?,
                phone: r.get(18)?,
                phone2: r.get(19)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 이 수강에서 가장 나중에 생긴 기록 — 추가·취소 직후 [안내 문자 작성]이 쓴다.
pub fn latest_of(conn: &Connection, enrollment_id: i64) -> AppResult<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM enroll_notice WHERE enrollment_id = ?1 ORDER BY id DESC LIMIT 1",
            params![enrollment_id],
            |r| r.get(0),
        )
        .optional()?)
}

// ─────────────────────────────────────────────── 상태

/// 사람이 고른 기록의 안내 상태를 바꾼다. 이미 완료한 것을 다시 완료해도 처음 시각을 지킨다.
pub fn set_status(conn: &Connection, ids: &[i64], status: &str) -> AppResult<usize> {
    if !matches!(status, "PENDING" | "DONE" | "SKIP") {
        return Err(AppError::invalid("알 수 없는 안내 상태입니다."));
    }
    Ok(conn.execute(
        "UPDATE enroll_notice
            SET status = ?2,
                done_at = CASE WHEN ?2 <> 'DONE' THEN NULL
                               ELSE COALESCE(done_at, datetime('now', 'localtime')) END
          WHERE id IN (SELECT value FROM json_each(?1)) AND status <> ?2",
        params![id_json(ids), status],
    )?)
}

/// 고른 번호를 한 값으로 묶는다. 수천 건을 골라도 SQL 변수 개수 제한에 걸리지 않는다.
fn id_json(ids: &[i64]) -> String {
    let list: Vec<String> = ids.iter().map(i64::to_string).collect();
    format!("[{}]", list.join(","))
}
