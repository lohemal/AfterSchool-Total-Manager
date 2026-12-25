//! 변경이력 (요구사항 §16).
//!
//! `target`은 그때 화면에 보이던 문구를 그대로 담은 **스냅샷**이다.
//! 학생 이름이나 부서명이 나중에 바뀌어도 이력은 그때의 표현을 지킨다.
//! `student_id`·`department_id`는 조회용이며 외래키를 걸지 않는다 —
//! 원본이 지워져도 이력은 남아야 한다.

use rusqlite::{params, Connection};

use crate::error::AppResult;
use crate::model::ChangeLog;

pub const ENROLL_ADD: &str = "ENROLL_ADD";
pub const ENROLL_EDIT: &str = "ENROLL_EDIT";
pub const ENROLL_CANCEL: &str = "ENROLL_CANCEL";
pub const ENROLL_RESTORE: &str = "ENROLL_RESTORE";
pub const CHARGE_EDIT: &str = "CHARGE_EDIT";
pub const DEPT_APPLY: &str = "DEPT_APPLY";
/// 부서 기준금액 수정 — **학생 금액에 반영한 일(`DEPT_APPLY`)과 다른 사건이다.**
/// 이쪽은 부서의 기준값만 바뀐 것이고, 학생이 실제 내는 금액은 아직 그대로다.
pub const DEPT_FEE_EDIT: &str = "DEPT_FEE_EDIT";
/// 정원 수정 (v0.1.7)
pub const DEPT_CAPACITY_EDIT: &str = "DEPT_CAPACITY_EDIT";
/// 수강 가능 학년 수정 (v0.1.7)
pub const DEPT_ALLOWED_GRADE_EDIT: &str = "DEPT_ALLOWED_GRADE_EDIT";
/// 전출일을 처음 지정 (v0.1.8)
pub const STUDENT_TRANSFER_SET: &str = "STUDENT_TRANSFER_SET";
/// 전출일을 고침 (v0.1.8)
pub const STUDENT_TRANSFER_EDIT: &str = "STUDENT_TRANSFER_EDIT";
/// 전출 정보를 지워 재학으로 되돌림 (v0.1.8)
pub const STUDENT_TRANSFER_CLEAR: &str = "STUDENT_TRANSFER_CLEAR";
/// 맞춤형 기본 차시 변경 (v0.1.8)
pub const DEPT_CUSTOM_EDIT: &str = "DEPT_CUSTOM_EDIT";
/// 작업공간 공통 휴업일 등록·삭제 (v0.1.8)
pub const WS_CLOSURE_ADD: &str = "WS_CLOSURE_ADD";
pub const WS_CLOSURE_DELETE: &str = "WS_CLOSURE_DELETE";
/// 부서 수업일 예외 지정·해제 (v0.1.8)
pub const DEPT_SESSION_EDIT: &str = "DEPT_SESSION_EDIT";
pub const DEPT_SESSION_CLEAR: &str = "DEPT_SESSION_CLEAR";
/// 맞춤형 차시당 단가 변경 (v0.1.8)
pub const YEAR_RATE_EDIT: &str = "YEAR_RATE_EDIT";
/// 부서 수강료 계산 설정 변경 (v0.1.15)
pub const DEPT_RULE_EDIT: &str = "DEPT_RULE_EDIT";
/// 학생 개별 추가징수·환불 등록 (v0.1.9)
pub const ADJUST_ADD: &str = "ADJUST_ADD";
/// 부서 일괄 추가징수·환불 등록·삭제 (v0.1.9)
pub const ADJUST_BATCH_ADD: &str = "ADJUST_BATCH_ADD";
pub const ADJUST_BATCH_DELETE: &str = "ADJUST_BATCH_DELETE";
/// 차액 기록 한 건 삭제 + 그 차액 원복 (v0.1.9)
pub const ADJUST_DELETE: &str = "ADJUST_DELETE";
/// 새 작업공간을 만들며 기존 작업공간의 운영자료를 가져온 일 (v0.1.6)
pub const WS_IMPORT: &str = "WS_IMPORT";

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        ENROLL_ADD => "수강 추가",
        ENROLL_EDIT => "수강 수정",
        ENROLL_CANCEL => "수강 취소",
        ENROLL_RESTORE => "수강 복원",
        CHARGE_EDIT => "금액 변경",
        DEPT_APPLY => "부서금액 재반영",
        DEPT_FEE_EDIT => "부서 기준금액 변경",
        DEPT_CAPACITY_EDIT => "정원 변경",
        DEPT_ALLOWED_GRADE_EDIT => "수강 가능 학년 변경",
        WS_IMPORT => "작업공간 자료 가져오기",
        STUDENT_TRANSFER_SET => "전출 예정 등록",
        STUDENT_TRANSFER_EDIT => "전출일 변경",
        STUDENT_TRANSFER_CLEAR => "전출 정보 해제",
        DEPT_CUSTOM_EDIT => "맞춤형 기본 차시 변경",
        WS_CLOSURE_ADD => "휴업일 등록",
        WS_CLOSURE_DELETE => "휴업일 삭제",
        DEPT_SESSION_EDIT => "수업일 조정",
        DEPT_SESSION_CLEAR => "수업일 조정 해제",
        YEAR_RATE_EDIT => "맞춤형 차시당 단가 변경",
        DEPT_RULE_EDIT => "수강료 계산 설정 변경",
        ADJUST_ADD => "추가징수·환불 등록",
        ADJUST_BATCH_ADD => "부서 일괄 추가징수·환불",
        ADJUST_BATCH_DELETE => "부서 일괄 조정 삭제",
        ADJUST_DELETE => "추가징수·환불 삭제·원복",
        "ELIGIBILITY" => "지원자격 변경",
        "GRANT" => "지원금 변경",
        "POLICY" => "지원정책 변경",
        _ => "기타",
    }
}

/// 이력 한 줄을 남긴다. 쓰기 트랜잭션 안에서 원본 변경과 같이 부른다.
#[allow(clippy::too_many_arguments)]
pub fn write(
    conn: &Connection,
    year_id: i64,
    workspace_id: Option<i64>,
    kind: &str,
    student_id: Option<i64>,
    department_id: Option<i64>,
    target: &str,
    before_value: &str,
    after_value: &str,
    reason: &str,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO change_log
           (year_id, workspace_id, kind, student_id, department_id,
            target, before_value, after_value, reason)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            year_id,
            workspace_id,
            kind,
            student_id,
            department_id,
            target,
            before_value,
            after_value,
            reason
        ],
    )?;
    Ok(())
}

/// 최근 이력부터. 작업공간·학생·종류로 좁힐 수 있다.
pub fn list(
    conn: &Connection,
    year_id: i64,
    workspace_id: Option<i64>,
    student_id: Option<i64>,
    kind: Option<&str>,
    limit: i64,
) -> AppResult<Vec<ChangeLog>> {
    let mut st = conn.prepare(
        "SELECT c.id, c.at, COALESCE(w.name, ''), c.kind,
                c.target, c.before_value, c.after_value, c.reason
           FROM change_log c
           LEFT JOIN workspace w ON w.id = c.workspace_id
          WHERE c.year_id = ?1
            AND (?2 IS NULL OR c.workspace_id = ?2)
            AND (?3 IS NULL OR c.student_id = ?3)
            AND (?4 IS NULL OR c.kind = ?4)
          ORDER BY c.at DESC, c.id DESC
          LIMIT ?5",
    )?;
    let rows = st
        .query_map(
            params![year_id, workspace_id, student_id, kind, limit],
            |r| {
                let kind: String = r.get(3)?;
                Ok(ChangeLog {
                    id: r.get(0)?,
                    at: r.get(1)?,
                    workspace_name: r.get(2)?,
                    kind_label: kind_label(&kind).to_string(),
                    kind,
                    target: r.get(4)?,
                    before_value: r.get(5)?,
                    after_value: r.get(6)?,
                    reason: r.get(7)?,
                })
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn count(conn: &Connection, year_id: i64) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM change_log WHERE year_id = ?1",
        params![year_id],
        |r| r.get(0),
    )?)
}
