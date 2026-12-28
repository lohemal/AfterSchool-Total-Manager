//! 수강 · 청구액 (Phase 2).
//!
//! 이 파일이 지키는 두 가지 원칙
//!
//! 1. **부서 기준금액을 고쳐도 이미 등록된 학생의 `charge`는 그대로 둔다** (§42-3).
//!    반영은 사람이 [부서금액 반영]을 눌렀을 때만 일어나고, 그때도 무엇이 바뀌는지
//!    먼저 보여 준다.
//! 2. **수강 취소는 행을 지우지 않는다** (§42-4). `status`만 `CANCELLED`로 바꾸고
//!    사유를 받는다. 부분 유니크 인덱스 덕분에 취소 후 다시 등록할 수 있다.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension, ToSql};

use crate::domain::{class_no, eligibility_active, grade_matches, parse_grades};
use crate::error::{AppError, AppResult};
use crate::model::{ApplyResult, CostItem, Enrollment, EnrollmentFilter, EnrollmentInput, Fee, FeeDiff, FeePick,
    Student, StudentDetail, SupportView, WorkspaceEnrollments, EnrollmentPage, SortSpec};
use crate::repo::change_log as log;

/// Excel 업로드 한 줄 (검증을 마친 상태).
#[derive(Debug, Clone)]
pub struct EnrollmentRow {
    pub student_id: i64,
    pub department_id: i64,
}

/// 학생별 수정 팝업에서 저장할 한 학생분.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentFeeEdit {
    pub enrollment_id: i64,
    pub fees: Vec<Fee>,
}

// ─────────────────────────────────────────────── 표시용 문자열

/// `40000` → `40,000`. 변경이력 문구에 쓴다.
pub fn won(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

pub fn dept_label(name: &str, class_name: &str) -> String {
    if class_name.trim().is_empty() {
        name.to_string()
    } else {
        format!("{name}{class_name}")
    }
}

pub fn student_label(grade: i64, class_no: &str, student_no: i64, name: &str) -> String {
    format!("{grade}학년 {class_no}반 {student_no}번 {name}")
}

/// `강사료 40,000 · 수용비 0 · 교재비 30,000 · 재료비 0` — 이력의 이전값/변경값.
pub(crate) fn fees_text(items: &[CostItem], fees: &[Fee]) -> String {
    items
        .iter()
        .map(|it| {
            let amount = fees
                .iter()
                .find(|f| f.item_code == it.code)
                .map(|f| f.amount)
                .unwrap_or(0);
            format!("{} {}", it.name, won(amount))
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

// ─────────────────────────────────────────────── 조회

struct Raw {
    id: i64,
    workspace_id: i64,
    student_id: i64,
    department_id: i64,
    grade: i64,
    class_no: String,
    student_no: i64,
    name: String,
    dept_name: String,
    dept_class_name: String,
    status: String,
    change_reason: String,
    updated_at: String,
}

const RAW_SELECT: &str = "
SELECT e.id, e.workspace_id, e.student_id, e.department_id,
       s.grade, s.class_no, s.student_no, s.name,
       d.name, d.class_name,
       e.status, e.change_reason, e.updated_at
FROM enrollment e
JOIN student s    ON s.id = e.student_id
JOIN department d ON d.id = e.department_id";

const RAW_ORDER: &str =
    " ORDER BY d.name, d.class_name, s.grade, s.class_sort, s.class_no, s.student_no";

/// 학생 우선 차례 — 학생별 징수 내역이 쓴다.
const STUDENT_ORDER: &str = " ORDER BY s.grade, s.class_sort, s.class_no, s.student_no,
                              s.name, d.name, d.class_name";

fn map_raw(r: &rusqlite::Row) -> rusqlite::Result<Raw> {
    Ok(Raw {
        id: r.get(0)?,
        workspace_id: r.get(1)?,
        student_id: r.get(2)?,
        department_id: r.get(3)?,
        grade: r.get(4)?,
        class_no: r.get(5)?,
        student_no: r.get(6)?,
        name: r.get(7)?,
        dept_name: r.get(8)?,
        dept_class_name: r.get(9)?,
        status: r.get(10)?,
        change_reason: r.get(11)?,
        updated_at: r.get(12)?,
    })
}

/// 여러 수강 건의 청구액을 한 번에 읽는다 (수강 수만큼 질의하지 않는다).
///
/// 돌려주는 둘째 값은 '학생별로 고친 금액이 하나라도 있는 수강'의 표시다.
#[allow(clippy::type_complexity)]
fn charges_of(
    conn: &Connection,
    ids: &[i64],
    items: &[CostItem],
) -> AppResult<(HashMap<i64, Vec<Fee>>, HashMap<i64, bool>)> {
    let mut out: HashMap<i64, Vec<Fee>> = HashMap::new();
    if ids.is_empty() {
        return Ok((out, HashMap::new()));
    }
    let list = ids
        .iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!(
        "SELECT enrollment_id, item_code, amount, is_overridden
           FROM charge WHERE enrollment_id IN ({list})"
    );
    let mut st = conn.prepare(&sql)?;
    let mut over: HashMap<i64, bool> = HashMap::new();
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)? == 1,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    for (eid, code, amount, is_over) in rows {
        out.entry(eid).or_default().push(Fee {
            item_code: code,
            amount,
        });
        if is_over {
            over.insert(eid, true);
        }
    }
    // 비용항목 차례대로 정렬하고, 없는 항목은 0원으로 채운다.
    for fees in out.values_mut() {
        let mut sorted = Vec::with_capacity(items.len());
        for it in items {
            let amount = fees
                .iter()
                .find(|f| f.item_code == it.code)
                .map(|f| f.amount)
                .unwrap_or(0);
            sorted.push(Fee {
                item_code: it.code.clone(),
                amount,
            });
        }
        *fees = sorted;
    }
    Ok((out, over))
}

/// 학년도의 지원자격을 한 번에 읽어 (학생 → [제도, 시작, 끝]) 로 만든다.
fn eligibility_map(
    conn: &Connection,
    year_id: i64,
) -> AppResult<HashMap<i64, Vec<(String, Option<String>, Option<String>)>>> {
    let mut st = conn.prepare(
        "SELECT student_id, program, valid_from, valid_to
           FROM support_eligibility WHERE year_id = ?1",
    )?;
    let mut out: HashMap<i64, Vec<(String, Option<String>, Option<String>)>> = HashMap::new();
    let rows = st
        .query_map(params![year_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (sid, program, from, to) in rows {
        out.entry(sid).or_default().push((program, from, to));
    }
    Ok(out)
}

/// 그 작업공간 기간에 유효한 제도만 뽑는다.
fn programs_at(
    elig: &HashMap<i64, Vec<(String, Option<String>, Option<String>)>>,
    student_id: i64,
    start: &str,
    end: &str,
) -> Vec<String> {
    let mut out: Vec<String> = elig
        .get(&student_id)
        .map(|rows| {
            rows.iter()
                .filter(|(_, f, t)| eligibility_active(f.as_deref(), t.as_deref(), start, end))
                .map(|(p, _, _)| p.clone())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out.dedup();
    out
}

fn enrich(
    conn: &Connection,
    raws: Vec<Raw>,
    items: &[CostItem],
    year_id: i64,
    ws_dates: &HashMap<i64, (String, String)>,
) -> AppResult<Vec<Enrollment>> {
    let ids: Vec<i64> = raws.iter().map(|r| r.id).collect();
    let (charges, overrides) = charges_of(conn, &ids, items)?;
    let elig = eligibility_map(conn, year_id)?;

    let empty = (String::new(), String::new());
    Ok(raws
        .into_iter()
        .map(|r| {
            let fees = charges.get(&r.id).cloned().unwrap_or_else(|| {
                items
                    .iter()
                    .map(|it| Fee {
                        item_code: it.code.clone(),
                        amount: 0,
                    })
                    .collect()
            });
            let total = fees.iter().map(|f| f.amount).sum();
            let (start, end) = ws_dates.get(&r.workspace_id).unwrap_or(&empty);
            Enrollment {
                id: r.id,
                student_id: r.student_id,
                department_id: r.department_id,
                grade: r.grade,
                class_no: r.class_no,
                student_no: r.student_no,
                name: r.name,
                programs: programs_at(&elig, r.student_id, start, end),
                dept_label: dept_label(&r.dept_name, &r.dept_class_name),
                dept_name: r.dept_name,
                dept_class_name: r.dept_class_name,
                fees,
                total,
                has_override: overrides.get(&r.id).copied().unwrap_or(false),
                status: r.status,
                change_reason: r.change_reason,
                updated_at: r.updated_at,
            }
        })
        .collect())
}

fn workspace_dates(conn: &Connection, year_id: i64) -> AppResult<HashMap<i64, (String, String)>> {
    let mut st =
        conn.prepare("SELECT id, start_date, end_date FROM workspace WHERE year_id = ?1")?;
    let rows = st
        .query_map(params![year_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                (r.get::<_, String>(1)?, r.get::<_, String>(2)?),
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows.into_iter().collect())
}

pub(crate) fn year_of_workspace(conn: &Connection, workspace_id: i64) -> AppResult<i64> {
    conn.query_row(
        "SELECT year_id FROM workspace WHERE id = ?1",
        params![workspace_id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("작업공간을 찾지 못했습니다."))
}

/// 수강생 명단. 실제 수강 자료가 있는 학생만 나온다 (요구사항 §5).
pub fn list(
    conn: &Connection,
    workspace_id: i64,
    items: &[CostItem],
    f: &EnrollmentFilter,
) -> AppResult<Vec<Enrollment>> {
    list_ordered(conn, workspace_id, items, f, RAW_ORDER)
}

/// 학생별 징수 내역용 — **학생 우선** 차례.
///
/// 수강생 명단은 부서 우선이다(부서별로 일하니까). 이 자료는 학생을 확인하는
/// 자료이므로 `학년 → 반 자연정렬 → 번호 → 이름 → 부서` 로 놓는다.
/// 걸러 내는 규칙은 명단과 똑같이 쓴다 — 두 곳이 달라지면 안 된다.
pub fn list_by_student(
    conn: &Connection,
    workspace_id: i64,
    items: &[CostItem],
    f: &EnrollmentFilter,
) -> AppResult<Vec<Enrollment>> {
    list_ordered(conn, workspace_id, items, f, STUDENT_ORDER)
}

/// 걸러 내는 조건을 SQL 로 만든다. 목록·건수·쪽 조회가 **같은 것**을 쓴다.
///
/// ## 지원유형도 여기서 거른다 (v0.1.6)
///
/// 예전에는 자격을 계산한 뒤 Rust 에서 걸렀다. 쪽 나누기를 넣으면 그 방식으로는
/// `LIMIT` 이 걸러지기 **전** 줄에 걸려 건수와 쪽이 어긋난다. 그래서 같은 규칙을
/// SQL 로 옮겼다 — 자격 기간이 작업공간 기간과 겹치면 유효하다
/// (`domain::eligibility_active` 와 같은 판정).
fn build_where(
    conn: &Connection,
    workspace_id: i64,
    f: &EnrollmentFilter,
) -> AppResult<(String, Vec<Box<dyn ToSql>>)> {
    let mut sql = String::from(" WHERE e.workspace_id = ?1");
    let mut args: Vec<Box<dyn ToSql>> = vec![Box::new(workspace_id)];

    if let Some(d) = f.department_id {
        args.push(Box::new(d));
        sql.push_str(&format!(" AND e.department_id = ?{}", args.len()));
    }
    if let Some(g) = f.grade {
        args.push(Box::new(g));
        sql.push_str(&format!(" AND s.grade = ?{}", args.len()));
    }
    if let Some(c) = f
        .class_no
        .as_ref()
        .map(|s| class_no::normalize(s))
        .filter(|s| !s.is_empty())
    {
        args.push(Box::new(c));
        sql.push_str(&format!(" AND s.class_no = ?{}", args.len()));
    }
    if let Some(st) = f.status.as_deref().filter(|s| !s.is_empty()) {
        args.push(Box::new(st.to_string()));
        sql.push_str(&format!(" AND e.status = ?{}", args.len()));
    }
    if let Some(q) = f.query.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        args.push(Box::new(format!("%{q}%")));
        let i = args.len();
        sql.push_str(&format!(
            " AND (s.name LIKE ?{i} OR d.name LIKE ?{i} OR d.class_name LIKE ?{i})"
        ));
    }

    if let Some(p) = f.program.as_deref().filter(|s| !s.is_empty()) {
        let ws = crate::repo::year::get_workspace(conn, workspace_id)?;
        let year_id = ws.year_id;
        // 이 학생에게 그 제도가 이 기간에 유효한가
        let 있다 = |args: &mut Vec<Box<dyn ToSql>>, program: Option<&str>| {
            args.push(Box::new(year_id));
            let y = args.len();
            args.push(Box::new(ws.end_date.clone()));
            let e = args.len();
            args.push(Box::new(ws.start_date.clone()));
            let s0 = args.len();
            let 제도 = match program {
                Some(p) => {
                    args.push(Box::new(p.to_string()));
                    format!(" AND el.program = ?{}", args.len())
                }
                None => String::new(),
            };
            format!(
                "EXISTS (SELECT 1 FROM support_eligibility el
                          WHERE el.student_id = e.student_id AND el.year_id = ?{y}{제도}
                            AND (el.valid_from IS NULL OR el.valid_from <= ?{e})
                            AND (el.valid_to   IS NULL OR el.valid_to   >= ?{s0}))"
            )
        };
        match p {
            "VOUCHER" | "FREE_VOUCHER" => {
                let frag = 있다(&mut args, Some(p));
                sql.push_str(&format!(" AND {frag}"));
            }
            "BOTH" => {
                let a = 있다(&mut args, Some("VOUCHER"));
                let b = 있다(&mut args, Some("FREE_VOUCHER"));
                sql.push_str(&format!(" AND {a} AND {b}"));
            }
            "NONE" => {
                let frag = 있다(&mut args, None);
                sql.push_str(&format!(" AND NOT {frag}"));
            }
            _ => {}
        }
    }
    Ok((sql, args))
}

fn list_ordered(
    conn: &Connection,
    workspace_id: i64,
    items: &[CostItem],
    f: &EnrollmentFilter,
    order: &str,
) -> AppResult<Vec<Enrollment>> {
    let year_id = year_of_workspace(conn, workspace_id)?;
    let (where_sql, args) = build_where(conn, workspace_id, f)?;
    let sql = format!("{RAW_SELECT}{where_sql}{order}");

    let mut st = conn.prepare(&sql)?;
    let refs: Vec<&dyn ToSql> = args.iter().map(|b| b.as_ref()).collect();
    let raws = st
        .query_map(refs.as_slice(), map_raw)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(st);

    let ws = workspace_dates(conn, year_id)?;
    enrich(conn, raws, items, year_id, &ws)
}

pub fn get(conn: &Connection, id: i64, items: &[CostItem]) -> AppResult<Enrollment> {
    let sql = format!("{RAW_SELECT} WHERE e.id = ?1");
    let raw = conn
        .query_row(&sql, params![id], map_raw)
        .optional()?
        .ok_or_else(|| AppError::not_found("수강 자료를 찾지 못했습니다."))?;
    let year_id = year_of_workspace(conn, raw.workspace_id)?;
    let ws = workspace_dates(conn, year_id)?;
    let mut rows = enrich(conn, vec![raw], items, year_id, &ws)?;
    rows.pop()
        .ok_or_else(|| AppError::not_found("수강 자료를 찾지 못했습니다."))
}

/// 한 부서의 수강생 (학생별 금액 수정 팝업).
pub fn by_department(
    conn: &Connection,
    workspace_id: i64,
    department_id: i64,
    items: &[CostItem],
) -> AppResult<Vec<Enrollment>> {
    list(
        conn,
        workspace_id,
        items,
        &EnrollmentFilter {
            department_id: Some(department_id),
            status: Some("ACTIVE".into()),
            ..Default::default()
        },
    )
}

// ─────────────────────────────────────────────── 부서 기준금액

/// 부서에 설정된 기준 수강료. 없는 항목은 0원.
fn base_fees(conn: &Connection, department_id: i64, items: &[CostItem]) -> AppResult<Vec<Fee>> {
    let mut st =
        conn.prepare("SELECT item_code, amount FROM department_fee WHERE department_id = ?1")?;
    let found: HashMap<String, i64> = st
        .query_map(params![department_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .collect();
    Ok(items
        .iter()
        .map(|it| Fee {
            item_code: it.code.clone(),
            amount: found.get(&it.code).copied().unwrap_or(0),
        })
        .collect())
}

/// 청구액을 쓴다. 부서 기준과 다르면 `is_overridden = 1`로 표시한다.
fn write_charges(
    conn: &Connection,
    enrollment_id: i64,
    fees: &[Fee],
    base: &[Fee],
) -> AppResult<()> {
    for f in fees {
        if f.amount < 0 {
            return Err(AppError::invalid("금액은 0원 이상이어야 합니다."));
        }
        let base_amount = base
            .iter()
            .find(|b| b.item_code == f.item_code)
            .map(|b| b.amount)
            .unwrap_or(0);
        let overridden = i64::from(f.amount != base_amount);
        conn.execute(
            "INSERT INTO charge (enrollment_id, item_code, amount, is_overridden)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(enrollment_id, item_code)
               DO UPDATE SET amount = excluded.amount, is_overridden = excluded.is_overridden",
            params![enrollment_id, f.item_code, f.amount, overridden],
        )?;
    }
    Ok(())
}

// ─────────────────────────────────────────────── 추가 · 수정 · 취소

struct Ctx {
    year_id: i64,
    student_label: String,
    dept_label: String,
    student_id: i64,
    department_id: i64,
}

fn ctx_of(conn: &Connection, workspace_id: i64, student_id: i64, department_id: i64) -> AppResult<Ctx> {
    let year_id = year_of_workspace(conn, workspace_id)?;
    let (grade, class_no, student_no, name): (i64, String, i64, String) = conn
        .query_row(
            "SELECT grade, class_no, student_no, name FROM student WHERE id = ?1",
            params![student_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("학생을 찾지 못했습니다."))?;
    let (dname, dclass): (String, String) = conn
        .query_row(
            "SELECT name, class_name FROM department WHERE id = ?1",
            params![department_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("부서를 찾지 못했습니다."))?;
    Ok(Ctx {
        year_id,
        student_label: student_label(grade, &class_no, student_no, &name),
        dept_label: dept_label(&dname, &dclass),
        student_id,
        department_id,
    })
}

pub fn create(
    conn: &Connection,
    workspace_id: i64,
    input: &EnrollmentInput,
    items: &[CostItem],
) -> AppResult<i64> {
    // 부서가 이 작업공간의 것인지 확인한다 — 다른 기간의 부서에 넣으면 안 된다.
    let dept_ws: i64 = conn
        .query_row(
            "SELECT workspace_id FROM department WHERE id = ?1",
            params![input.department_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("부서를 찾지 못했습니다."))?;
    if dept_ws != workspace_id {
        return Err(AppError::invalid(
            "다른 작업공간의 부서입니다. 현재 작업공간의 부서를 골라 주세요.",
        ));
    }

    // 이미 떠난 학생은 새로 넣지 않는다. 화면에서도 거르지만 막는 곳은 여기
    // 하나다 — Excel 업로드처럼 화면을 거치지 않는 길이 있기 때문이다.
    // 전출 **예정**은 그날까지 재학생이므로 막지 않는다 (설계안 29-6).
    crate::repo::student::guard_enrollable(conn, input.student_id)?;

    let ctx = ctx_of(conn, workspace_id, input.student_id, input.department_id)?;

    conn.execute(
        "INSERT INTO enrollment (workspace_id, student_id, department_id) VALUES (?1, ?2, ?3)",
        params![workspace_id, input.student_id, input.department_id],
    )
    .map_err(|e| {
        if e.to_string().contains("enrollment.department_id") {
            AppError::new(
                "CONFLICT",
                format!("{}은(는) {} 부서를 이미 수강 중입니다.", ctx.student_label, ctx.dept_label),
            )
        } else {
            e.into()
        }
    })?;
    let id = conn.last_insert_rowid();

    let base = base_fees(conn, input.department_id, items)?;
    let fees = if input.fees.is_empty() {
        base.clone()
    } else {
        input.fees.clone()
    };
    write_charges(conn, id, &fees, &base)?;

    log::write(
        conn,
        ctx.year_id,
        Some(workspace_id),
        log::ENROLL_ADD,
        Some(ctx.student_id),
        Some(ctx.department_id),
        &format!("{} / {}", ctx.student_label, ctx.dept_label),
        "",
        &fees_text(items, &fees),
        input.reason.as_deref().unwrap_or(""),
    )?;
    Ok(id)
}

/// Excel 업로드 반영. 이미 수강 중인 건은 건너뛴다(검증에서 이미 걸렀지만 한 번 더).
pub fn create_bulk(
    conn: &Connection,
    workspace_id: i64,
    rows: &[EnrollmentRow],
    items: &[CostItem],
) -> AppResult<(usize, usize)> {
    let mut added = 0;
    let mut skipped = 0;
    for r in rows {
        let exists: Option<i64> = conn
            .query_row(
                "SELECT id FROM enrollment
                  WHERE workspace_id = ?1 AND student_id = ?2 AND department_id = ?3
                    AND status = 'ACTIVE'",
                params![workspace_id, r.student_id, r.department_id],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_some() {
            skipped += 1;
            continue;
        }
        create(
            conn,
            workspace_id,
            &EnrollmentInput {
                student_id: r.student_id,
                department_id: r.department_id,
                fees: Vec::new(),
                reason: Some("Excel 업로드".into()),
            },
            items,
        )?;
        added += 1;
    }
    Ok((added, skipped))
}

/// 금액만 고친다. 학생·부서는 식별정보이므로 바꾸지 않는다
/// (부서를 옮기려면 취소하고 다시 등록한다).
pub fn update_fees(
    conn: &Connection,
    id: i64,
    fees: &[Fee],
    reason: &str,
    items: &[CostItem],
) -> AppResult<()> {
    let before = get(conn, id, items)?;
    let base = base_fees(conn, before.department_id, items)?;
    write_charges(conn, id, fees, &base)?;
    conn.execute(
        "UPDATE enrollment SET updated_at = datetime('now', 'localtime') WHERE id = ?1",
        params![id],
    )?;

    let after_text = fees_text(items, fees);
    let before_text = fees_text(items, &before.fees);
    if before_text == after_text {
        return Ok(()); // 바뀐 것이 없으면 이력을 남기지 않는다
    }
    let year_id = year_of_workspace(conn, workspace_of(conn, id)?)?;
    log::write(
        conn,
        year_id,
        Some(workspace_of(conn, id)?),
        log::CHARGE_EDIT,
        Some(before.student_id),
        Some(before.department_id),
        &format!(
            "{} / {}",
            student_label(before.grade, &before.class_no, before.student_no, &before.name),
            before.dept_label
        ),
        &before_text,
        &after_text,
        reason,
    )?;
    Ok(())
}

fn workspace_of(conn: &Connection, enrollment_id: i64) -> AppResult<i64> {
    conn.query_row(
        "SELECT workspace_id FROM enrollment WHERE id = ?1",
        params![enrollment_id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("수강 자료를 찾지 못했습니다."))
}

/// 수강 취소 — 행을 지우지 않고 상태만 바꾼다 (§42-4).
///
/// ## 취소는 전액 0원이 아니다 (v0.1.3)
///
/// 중도에 그만두어도 이미 발생한 비용은 징수한다. 교재비·재료비는 배부한
/// 뒤라면 환불하지 않고, 강사료·수용비는 실제 수강한 만큼 받는다.
/// 그래서 취소할 때 **최종 징수금액을 함께 받는다.**
///
/// `fees` 가 `None` 이면 지금 금액을 그대로 둔다. 프로그램이 금액을 스스로
/// 정하지 않는다 — 실제 상황은 담당자만 안다.
///
/// 금액 수정과 상태 변경과 이력을 **한 트랜잭션**으로 처리한다
/// (`Db::write` 가 감싼다). 따로 하면 "취소는 됐는데 금액은 그대로"가 남는다.
pub fn cancel(
    conn: &Connection,
    id: i64,
    fees: Option<&[Fee]>,
    reason: &str,
    items: &[CostItem],
) -> AppResult<()> {
    let before = get(conn, id, items)?;
    if before.status == "CANCELLED" {
        return Err(AppError::invalid("이미 취소된 수강입니다."));
    }
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(AppError::invalid("변경사유를 입력해 주세요."));
    }
    let ws = workspace_of(conn, id)?;

    // 1) 최종 징수금액
    if let Some(fees) = fees {
        let base = base_fees(conn, before.department_id, items)?;
        write_charges(conn, id, fees, &base)?;
    }

    // 2) 상태
    conn.execute(
        "UPDATE enrollment
            SET status = 'CANCELLED', change_reason = ?2,
                updated_at = datetime('now', 'localtime')
          WHERE id = ?1",
        params![id, reason],
    )?;

    // 3) 이력 — 한 번의 취소를 한 줄로 남긴다. 상태와 금액을 두 줄로 쪼개면
    //    "왜 금액이 줄었나"를 두 줄을 맞춰 봐야 알 수 있다.
    let after = get(conn, id, items)?;
    log::write(
        conn,
        year_of_workspace(conn, ws)?,
        Some(ws),
        log::ENROLL_CANCEL,
        Some(before.student_id),
        Some(before.department_id),
        &format!(
            "{} / {}",
            student_label(before.grade, &before.class_no, before.student_no, &before.name),
            before.dept_label
        ),
        &status_fees_text(items, "수강중", &before.fees, before.total),
        &status_fees_text(items, "취소", &after.fees, after.total),
        reason,
    )?;
    crate::repo::notice::record(conn, id, crate::repo::notice::CANCEL)?;
    Ok(())
}

/// `취소 · 강사료 15,000 · … · 합계 41,500` — 이력의 이전값/변경값.
fn status_fees_text(items: &[CostItem], status: &str, fees: &[Fee], total: i64) -> String {
    format!(
        "{status} · {} · 합계 {}",
        fees_text(items, fees),
        won(total)
    )
}

/// 취소한 수강을 되돌린다.
///
/// **금액을 저절로 되돌리지 않는다** (v0.1.3). 취소할 때 담당자가 확정한
/// 징수금액을 그대로 둔다 — 프로그램이 임의로 부서 기준금액으로 바꾸면 그
/// 판단이 조용히 사라진다. 다시 받아야 한다면 `reset_fees = true`로 부른다.
pub fn restore(
    conn: &Connection,
    id: i64,
    reset_fees: bool,
    reason: &str,
    items: &[CostItem],
) -> AppResult<()> {
    let row = get(conn, id, items)?;
    if row.status == "ACTIVE" {
        return Err(AppError::invalid("이미 수강 중입니다."));
    }
    let ws = workspace_of(conn, id)?;
    conn.execute(
        "UPDATE enrollment
            SET status = 'ACTIVE', change_reason = ?2,
                updated_at = datetime('now', 'localtime')
          WHERE id = ?1",
        params![id, reason.trim()],
    )
    .map_err(|e| {
        if e.to_string().contains("enrollment.department_id") {
            AppError::new(
                "CONFLICT",
                "같은 학생이 같은 부서를 이미 수강 중이라 되돌릴 수 없습니다. 새로 등록된 건을 확인해 주세요.",
            )
        } else {
            e.into()
        }
    })?;

    // 사람이 고른 경우에만 부서 기준금액으로 되돌린다.
    if reset_fees {
        let base = base_fees(conn, row.department_id, items)?;
        write_charges(conn, id, &base, &base)?;
    }

    let after = get(conn, id, items)?;
    log::write(
        conn,
        year_of_workspace(conn, ws)?,
        Some(ws),
        log::ENROLL_RESTORE,
        Some(row.student_id),
        Some(row.department_id),
        &format!(
            "{} / {}",
            student_label(row.grade, &row.class_no, row.student_no, &row.name),
            row.dept_label
        ),
        &status_fees_text(items, "취소", &row.fees, row.total),
        &status_fees_text(items, "수강중", &after.fees, after.total),
        reason.trim(),
    )?;
    crate::repo::notice::record(conn, id, crate::repo::notice::ADD)?;
    Ok(())
}

/// 학생별 금액 수정 팝업 저장 — 바뀐 학생의 `charge`만 고친다.
/// 부서 기준금액은 건드리지 않는다 (요구사항 §12).
pub fn save_student_fees(
    conn: &Connection,
    edits: &[StudentFeeEdit],
    reason: &str,
    items: &[CostItem],
) -> AppResult<i64> {
    let mut changed = 0;
    for e in edits {
        let before = get(conn, e.enrollment_id, items)?;
        if fees_text(items, &before.fees) == fees_text(items, &e.fees) {
            continue;
        }
        update_fees(conn, e.enrollment_id, &e.fees, reason, items)?;
        changed += 1;
    }
    Ok(changed)
}

// ─────────────────────────────────────────────── 부서 기준금액 재반영

/// 부서 기준금액과 실제 청구액이 어긋난 칸을 모두 찾는다.
///
/// **바뀔 것만** 돌려준다 — 같은 값은 목록에 넣지 않는다.
pub fn fee_diff(
    conn: &Connection,
    workspace_id: i64,
    department_id: Option<i64>,
    items: &[CostItem],
) -> AppResult<Vec<FeeDiff>> {
    let names: HashMap<&str, &str> = items
        .iter()
        .map(|i| (i.code.as_str(), i.name.as_str()))
        .collect();

    let mut st = conn.prepare(
        "SELECT e.id, s.id, s.grade, s.class_no, s.student_no, s.name,
                d.id, d.name, d.class_name,
                c.item_code, c.amount, c.is_overridden,
                COALESCE(f.amount, 0),
                EXISTS (SELECT 1 FROM billing_adjustment b WHERE b.enrollment_id = e.id)
                  OR EXISTS (SELECT 1 FROM charge x
                              WHERE x.enrollment_id = e.id AND x.is_overridden = 1)
           FROM enrollment e
           JOIN student s        ON s.id = e.student_id
           JOIN department d     ON d.id = e.department_id
           JOIN charge c         ON c.enrollment_id = e.id
           LEFT JOIN department_fee f
                  ON f.department_id = d.id AND f.item_code = c.item_code
          WHERE e.workspace_id = ?1
            AND e.status = 'ACTIVE'
            AND (?2 IS NULL OR e.department_id = ?2)
            AND c.amount <> COALESCE(f.amount, 0)
          ORDER BY d.name, d.class_name, s.grade, s.class_sort, s.class_no, s.student_no",
    )?;

    let rows = st
        .query_map(params![workspace_id, department_id], |r| {
            let code: String = r.get(9)?;
            Ok(FeeDiff {
                enrollment_id: r.get(0)?,
                student_id: r.get(1)?,
                grade: r.get(2)?,
                class_no: r.get(3)?,
                student_no: r.get(4)?,
                name: r.get(5)?,
                department_id: r.get(6)?,
                dept_label: dept_label(&r.get::<_, String>(7)?, &r.get::<_, String>(8)?),
                item_name: names.get(code.as_str()).copied().unwrap_or("").to_string(),
                item_code: code,
                current: r.get(10)?,
                is_overridden: r.get::<_, i64>(11)? == 1,
                base: r.get(12)?,
                is_protected: r.get(13)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    // 비용항목 차례로 다시 정렬한다 (SQL의 item_code 순서는 뜻이 없다).
    let order: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .map(|(i, it)| (it.code.as_str(), i))
        .collect();
    let mut rows = rows;
    rows.sort_by(|a, b| {
        a.dept_label
            .cmp(&b.dept_label)
            .then(a.grade.cmp(&b.grade))
            // 숫자 반이 1, 10, 2 로 놓이지 않도록 반 정렬 규칙을 쓴다.
            .then(class_no::cmp(&a.class_no, &b.class_no))
            .then(a.student_no.cmp(&b.student_no))
            .then(
                order
                    .get(a.item_code.as_str())
                    .copied()
                    .unwrap_or(usize::MAX)
                    .cmp(&order.get(b.item_code.as_str()).copied().unwrap_or(usize::MAX)),
            )
    });
    Ok(rows)
}

/// 재반영 방식.
///
/// * `KEEP_EDITED` — 학생별로 고친 금액은 그대로 두고 나머지만 맞춘다 (권장)
/// * `ALL`         — 학생별 수정까지 포함해 전부 기준금액으로 맞춘다
/// * `SELECTED`    — 미리보기에서 고른 칸만 맞춘다
/// * `GUARDED`     — 고른 칸 가운데 **보호할 수강**(`FeeDiff::is_protected`)은 뺀다.
///   수강료 일괄 계산이 쓴다. 화면이 옛 자료를 들고 있어도 여기서 지금 자료로 다시 거른다
pub fn apply_fees(
    conn: &Connection,
    workspace_id: i64,
    department_id: Option<i64>,
    mode: &str,
    picks: &[FeePick],
    reason: &str,
    items: &[CostItem],
) -> AppResult<ApplyResult> {
    let diffs = fee_diff(conn, workspace_id, department_id, items)?;
    let picked: std::collections::HashSet<(i64, &str)> = picks
        .iter()
        .map(|p| (p.enrollment_id, p.item_code.as_str()))
        .collect();

    let mut kept = 0;
    let mut targets: HashMap<i64, Vec<&FeeDiff>> = HashMap::new();
    for d in &diffs {
        let take = match mode {
            "ALL" => true,
            "KEEP_EDITED" => !d.is_overridden,
            "SELECTED" => picked.contains(&(d.enrollment_id, d.item_code.as_str())),
            "GUARDED" => {
                !d.is_protected && picked.contains(&(d.enrollment_id, d.item_code.as_str()))
            }
            _ => return Err(AppError::invalid("알 수 없는 반영 방식입니다.")),
        };
        if take {
            targets.entry(d.enrollment_id).or_default().push(d);
        } else if mode == "GUARDED" {
            // 고른 칸 가운데 지킨 것만 센다 — 고르지 않은 부서의 학생은 이 일과 무관하다
            kept += i64::from(picked.contains(&(d.enrollment_id, d.item_code.as_str())));
        } else if d.is_overridden {
            kept += 1;
        }
    }

    let mut changed = 0;
    let year_id = year_of_workspace(conn, workspace_id)?;
    for (eid, cells) in &targets {
        let before = get(conn, *eid, items)?;
        let mut fees = before.fees.clone();
        for cell in cells {
            if let Some(f) = fees.iter_mut().find(|f| f.item_code == cell.item_code) {
                f.amount = cell.base;
            }
            changed += 1;
        }
        let base = base_fees(conn, before.department_id, items)?;
        write_charges(conn, *eid, &fees, &base)?;
        conn.execute(
            "UPDATE enrollment SET updated_at = datetime('now', 'localtime') WHERE id = ?1",
            params![eid],
        )?;
        log::write(
            conn,
            year_id,
            Some(workspace_id),
            log::DEPT_APPLY,
            Some(before.student_id),
            Some(before.department_id),
            &format!(
                "{} / {}",
                student_label(before.grade, &before.class_no, before.student_no, &before.name),
                before.dept_label
            ),
            &fees_text(items, &before.fees),
            &fees_text(items, &fees),
            reason,
        )?;
    }

    Ok(ApplyResult {
        changed,
        kept,
        enrollments: targets.len() as i64,
    })
}

/// 고른 칸에서 보호할 수강을 뺀다. 차액 등록(`adjustment::create_batch`)과 **같은
/// 트랜잭션**에서 불러야 한다.
pub fn drop_protected(
    conn: &Connection,
    workspace_id: i64,
    department_id: i64,
    picks: &[FeePick],
    items: &[CostItem],
) -> AppResult<Vec<FeePick>> {
    let locked: std::collections::HashSet<i64> =
        fee_diff(conn, workspace_id, Some(department_id), items)?
            .iter()
            .filter(|d| d.is_protected)
            .map(|d| d.enrollment_id)
            .collect();
    Ok(picks.iter().filter(|p| !locked.contains(&p.enrollment_id)).cloned().collect())
}

// ─────────────────────────────────────────────── 학생 상세정보

/// 조회 전용. **지원금 사용액·잔액을 여기서 계산하지 않는다** — Phase 3에서
/// 정산 결과를 연결한다. 없는 숫자를 지어내면 사람이 그것을 믿게 된다.
pub fn student_detail(
    conn: &Connection,
    year_id: i64,
    student_id: i64,
    items: &[CostItem],
) -> AppResult<StudentDetail> {
    #[allow(clippy::type_complexity)]
    let (grade, class_no, student_no, name, note, transfer_out_date, phone, phone2): (
        i64,
        String,
        i64,
        String,
        String,
        Option<String>,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT grade, class_no, student_no, name, note, transfer_out_date, phone, phone2
               FROM student WHERE id = ?1",
            params![student_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("학생을 찾지 못했습니다."))?;

    // 지원자격 — 기간까지 문구로 만든다
    let mut supports = Vec::new();
    for (code, label) in [("VOUCHER", "방과후 이용권"), ("FREE_VOUCHER", "자유수강권")] {
        let mut st = conn.prepare(
            "SELECT valid_from, valid_to FROM support_eligibility
              WHERE year_id = ?1 AND student_id = ?2 AND program = ?3
              ORDER BY COALESCE(valid_from, '0000-01-01')",
        )?;
        let periods = st
            .query_map(params![year_id, student_id, code], |r| {
                let from: Option<String> = r.get(0)?;
                let to: Option<String> = r.get(1)?;
                Ok(match (from, to) {
                    (None, None) => "학년도 내내".to_string(),
                    (f, t) => format!(
                        "{} ~ {}",
                        f.unwrap_or_else(|| "학년도 시작".into()),
                        t.unwrap_or_else(|| "학년도 끝".into())
                    ),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(st);

        let targets: Option<String> = conn
            .query_row(
                "SELECT target_grades FROM support_policy WHERE year_id = ?1 AND program = ?2",
                params![year_id, code],
                |r| r.get(0),
            )
            .optional()?;
        let targets = parse_grades(&targets.unwrap_or_default());

        supports.push(SupportView {
            program: code.to_string(),
            program_label: label.to_string(),
            eligible: !periods.is_empty(),
            grade_mismatch: !periods.is_empty() && !grade_matches(&targets, grade),
            periods,
        });
    }

    // 작업공간별 수강내역 — 최근 작업공간이 먼저
    let ws_dates = workspace_dates(conn, year_id)?;
    let mut st = conn.prepare(
        "SELECT id, name, start_date, end_date FROM workspace
          WHERE year_id = ?1 ORDER BY start_date DESC, end_date DESC, id DESC",
    )?;
    let all_ws = st
        .query_map(params![year_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(st);

    let mut workspaces = Vec::new();
    for (id, name, start, end) in all_ws {
        let sql = format!("{RAW_SELECT} WHERE e.workspace_id = ?1 AND e.student_id = ?2{RAW_ORDER}");
        let mut st = conn.prepare(&sql)?;
        let raws = st
            .query_map(params![id, student_id], map_raw)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(st);
        if raws.is_empty() {
            continue; // 수강이 없는 작업공간은 보여 주지 않는다
        }
        let rows = enrich(conn, raws, items, year_id, &ws_dates)?;
        let active_total = rows
            .iter()
            .filter(|r| r.status == "ACTIVE")
            .map(|r| r.total)
            .sum();
        workspaces.push(WorkspaceEnrollments {
            workspace_id: id,
            workspace_name: name,
            start_date: start,
            end_date: end,
            rows,
            active_total,
        });
    }

    // 지원유형은 학년도 전체 기준 (상세 화면의 머리말용)
    let elig = eligibility_map(conn, year_id)?;
    let mut programs: Vec<String> = elig
        .get(&student_id)
        .map(|v| v.iter().map(|(p, _, _)| p.clone()).collect())
        .unwrap_or_default();
    programs.sort();
    programs.dedup();

    Ok(StudentDetail {
        student: Student {
            id: student_id,
            grade,
            class_no,
            student_no,
            name,
            note,
            programs,
            enrolment: crate::repo::student::enrolment_code(transfer_out_date.as_deref())
                .to_string(),
            transfer_out_date,
            phone,
            phone2,
        },
        supports,
        workspaces,
    })
}

pub fn count_active(conn: &Connection, workspace_id: i64) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM enrollment WHERE workspace_id = ?1 AND status = 'ACTIVE'",
        params![workspace_id],
        |r| r.get(0),
    )?)
}

/// 학생·부서로 이미 수강 중인지 본다. Excel 검증에서 쓴다.
pub fn active_exists(
    conn: &Connection,
    workspace_id: i64,
    student_id: i64,
    department_id: i64,
) -> AppResult<bool> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM enrollment
          WHERE workspace_id = ?1 AND student_id = ?2 AND department_id = ?3 AND status = 'ACTIVE'",
        params![workspace_id, student_id, department_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// 이 작업공간의 수강 자료를 모두 지운다 (요구사항 §30·§7).
///
/// 취소 상태까지 함께 사라지므로 **명령 계층에서 자동백업을 남긴 뒤**에만 부른다.
pub fn delete_all(conn: &Connection, workspace_id: i64) -> AppResult<usize> {
    crate::repo::adjustment::block_for_workspace(conn, workspace_id)?;
    let n = conn.execute(
        "DELETE FROM enrollment WHERE workspace_id = ?1",
        params![workspace_id],
    )?;
    let year_id = year_of_workspace(conn, workspace_id)?;
    log::write(
        conn,
        year_id,
        Some(workspace_id),
        log::ENROLL_CANCEL,
        None,
        None,
        "수강 자료 전체",
        &format!("{n}건"),
        "삭제",
        "전체 삭제",
    )?;
    Ok(n)
}

// ─────────────────────────────────────────── 다중 정렬 · 쪽 나누기 (v0.1.6)

/// 정렬 key 하나를 SQL 조각으로 바꾼다.
///
/// **화면이 보낸 글자를 SQL 에 그대로 넣지 않는다.** 여기 적힌 이름만 받아들이고
/// 그 밖은 `None` 이다. 비용항목 열은 코드가 DB 의 `cost_item` 에서 오지만, 그래도
/// 글자를 한 번 더 검사한 뒤에만 쓴다.
fn sort_sql(key: &str, items: &[CostItem]) -> Option<Vec<String>> {
    let one = |s: &str| Some(vec![s.to_string()]);
    match key {
        "grade" => return one("s.grade"),
        // 반은 자연정렬 — `1, 2, 10, 가람`. 열이 둘이므로 따로 담는다.
        // `01` 과 `1` 은 여전히 다른 값이다.
        "classNo" => {
            return Some(vec!["s.class_sort".to_string(), "s.class_no".to_string()])
        }
        "studentNo" => return one("s.student_no"),
        "name" => return one("s.name"),
        "dept" => return Some(vec!["d.name".to_string(), "d.class_name".to_string()]),
        "status" => return one("e.status"),
        "updatedAt" => return one("e.updated_at"),
        "total" => {
            return one(
                "(SELECT COALESCE(SUM(c.amount), 0) FROM charge c WHERE c.enrollment_id = e.id)",
            )
        }
        _ => {}
    }

    // 비용항목 한 칸 (강사료 · 수용비 · …)
    let known = items.iter().any(|i| i.code == key);
    let safe = key
        .chars()
        .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit());
    if known && safe {
        return Some(vec![format!(
            "(SELECT COALESCE(SUM(c.amount), 0) FROM charge c
               WHERE c.enrollment_id = e.id AND c.item_code = '{key}')"
        )]);
    }
    None
}

/// 사용자가 고른 차례를 `ORDER BY` 로 만든다.
///
/// 하나도 고르지 않았으면 **이 화면이 원래 쓰던 차례**를 그대로 쓴다.
/// 맨 끝에는 언제나 `e.id` 를 붙인다 — 값이 같을 때 줄 차례가 실행마다 흔들리면
/// 쪽을 넘길 때 같은 학생이 두 번 보이거나 빠진다.
fn order_sql(sort: &[SortSpec], items: &[CostItem]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for s in sort.iter().take(MAX_SORT) {
        let Some(expr) = sort_sql(&s.key, items) else {
            continue;
        };
        let dir = if s.dir.eq_ignore_ascii_case("DESC") {
            "DESC"
        } else {
            "ASC"
        };
        // 한 key 가 두 열로 펼쳐질 수 있다 (반 = class_sort, class_no)
        for e in expr {
            parts.push(format!("{e} {dir}"));
        }
    }
    if parts.is_empty() {
        return format!("{RAW_ORDER}, e.id");
    }
    format!(" ORDER BY {}, e.id", parts.join(", "))
}

/// 동시에 쓸 수 있는 정렬 조건 수.
pub const MAX_SORT: usize = 5;

/// 쪽 하나만 읽는다.
///
/// ```text
/// WHERE(필터) → ORDER BY(다중 정렬) → LIMIT / OFFSET
/// ```
///
/// 전체를 읽어 화면에서 자르지 않는다. 건수는 `COUNT(*)` 로 따로 센다.
pub fn list_page(
    conn: &Connection,
    workspace_id: i64,
    items: &[CostItem],
    f: &EnrollmentFilter,
    sort: &[SortSpec],
    page: i64,
    page_size: i64,
) -> AppResult<EnrollmentPage> {
    let page_size = page_size.clamp(1, 1000);
    let year_id = year_of_workspace(conn, workspace_id)?;
    let (where_sql, args) = build_where(conn, workspace_id, f)?;
    let refs: Vec<&dyn ToSql> = args.iter().map(|b| b.as_ref()).collect();

    // 건수 — 줄을 읽지 않고 센다.
    let count_sql = format!(
        "SELECT COUNT(*), COALESCE(SUM(CASE WHEN e.status = 'ACTIVE' THEN 1 ELSE 0 END), 0)
           FROM enrollment e
           JOIN student s    ON s.id = e.student_id
           JOIN department d ON d.id = e.department_id{where_sql}"
    );
    let (total, active_total): (i64, i64) =
        conn.query_row(&count_sql, refs.as_slice(), |r| Ok((r.get(0)?, r.get(1)?)))?;

    let page_count = if total == 0 {
        1
    } else {
        (total + page_size - 1) / page_size
    };
    // 자료가 줄어 지금 쪽이 사라졌으면 마지막 쪽을 준다 — 빈 화면을 보여 주지 않는다.
    let page = page.clamp(1, page_count);
    let offset = (page - 1) * page_size;

    let sql = format!(
        "{RAW_SELECT}{where_sql}{} LIMIT {page_size} OFFSET {offset}",
        order_sql(sort, items)
    );
    let mut st = conn.prepare(&sql)?;
    let raws = st
        .query_map(refs.as_slice(), map_raw)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(st);

    // 항목별 합계도 전체에서 낸다 — 쪽만의 합을 보여 주면 사실과 다르다.
    let mut fee_sum: Vec<Fee> = Vec::new();
    let mut amount_total = 0i64;
    for it in items {
        let sum_sql = format!(
            "SELECT COALESCE(SUM(c.amount), 0)
               FROM charge c
               JOIN enrollment e ON e.id = c.enrollment_id
               JOIN student s    ON s.id = e.student_id
               JOIN department d ON d.id = e.department_id{where_sql}
                AND e.status = 'ACTIVE' AND c.item_code = ?{}",
            args.len() + 1
        );
        let mut with_code: Vec<&dyn ToSql> = refs.clone();
        let code: &dyn ToSql = &it.code;
        with_code.push(code);
        let v: i64 = conn.query_row(&sum_sql, with_code.as_slice(), |r| r.get(0))?;
        amount_total += v;
        fee_sum.push(Fee {
            item_code: it.code.clone(),
            amount: v,
        });
    }

    let ws = workspace_dates(conn, year_id)?;
    let rows = enrich(conn, raws, items, year_id, &ws)?;

    Ok(EnrollmentPage {
        rows,
        total,
        active_total,
        fees: fee_sum,
        amount_total,
        page,
        page_size,
        page_count,
    })
}

/// 필터 드롭다운에 채울 값.
///
/// 예전에는 전체 명단을 한 번 더 읽어 여기서 뽑았다. 그러면 쪽을 나눠도 무거운
/// 조회가 그대로 남는다.
pub fn filter_options(
    conn: &Connection,
    workspace_id: i64,
) -> AppResult<crate::model::EnrollmentFilterOptions> {
    let mut st = conn.prepare(
        "SELECT DISTINCT s.grade, s.class_no, s.class_sort
           FROM enrollment e JOIN student s ON s.id = e.student_id
          WHERE e.workspace_id = ?1
          ORDER BY s.grade, s.class_sort, s.class_no",
    )?;
    let rows: Vec<(i64, String)> = st
        .query_map(params![workspace_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(st);

    let mut grades: Vec<i64> = Vec::new();
    let mut classes: Vec<crate::model::GradeClass> = Vec::new();
    for (grade, class_no) in rows {
        if !grades.contains(&grade) {
            grades.push(grade);
        }
        classes.push(crate::model::GradeClass { grade, class_no });
    }
    Ok(crate::model::EnrollmentFilterOptions { grades, classes })
}
