//! 부서별 수강료 자동 계산 (v0.1.15).
//!
//! ## 저장하는 것은 계산 방법뿐이다
//!
//! 항목마다 `단위 · 단가`, 요일마다 `차시`. 줄이 없는 항목은 **수기 입력**이다.
//! 수업 횟수와 차시는 저장하지 않고 늘 다시 센다 — 맞춤형 강사료와 **같은 함수**
//! (`custom_fee::session_days`)로 세므로 휴업일·휴강·보강이 두 화면에서 똑같다.
//!
//! ```text
//! 1차시당        단가 × 총 차시
//! 2차시당        단가 × 총 차시 ÷ 2     (1원 미만이 생기면 계산하지 않고 알린다)
//! 수업 1회당      단가 × 수업 횟수
//! ```
//!
//! ## 금액은 사람이 확정할 때만 바뀐다
//!
//! 여기서 고치는 것은 부서 **기준금액**(`department_fee`)까지다. 학생이 실제로 내는
//! `charge` 는 기존 [부서금액 반영](`enrollment::apply_fees`)만 고친다. 기간·휴업일·
//! 요일이 바뀌어 계산 결과가 달라져도 확정 금액을 저절로 고치지 않고, 다르다는 것만
//! 알린다(`DeptCalc::changed`).

use std::collections::HashMap;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::domain::{parse_days, DAY_ORDER};
use crate::error::{AppError, AppResult};
use crate::model::{Closure, CostItem, DepartmentInput, Fee, SessionDay, SessionKind, Workspace};
use crate::repo;
use crate::repo::custom_fee::{self, Calendar};
use crate::repo::enrollment::{dept_label, won};

// ─────────────────────────────────────────────── 설정

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Unit {
    PerSession,
    PerTwoSessions,
    PerClass,
}

impl Unit {
    fn code(self) -> &'static str {
        match self {
            Unit::PerSession => "PER_SESSION",
            Unit::PerTwoSessions => "PER_TWO_SESSIONS",
            Unit::PerClass => "PER_CLASS",
        }
    }
    fn from_code(code: &str) -> Option<Self> {
        [Unit::PerSession, Unit::PerTwoSessions, Unit::PerClass]
            .into_iter()
            .find(|u| u.code() == code)
    }
    fn label(self) -> &'static str {
        match self {
            Unit::PerSession => "1차시당",
            Unit::PerTwoSessions => "2차시당",
            Unit::PerClass => "수업 1회당",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeRule {
    pub item_code: String,
    pub unit: Unit,
    pub unit_price: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySessions {
    pub day: String,
    pub sessions: i64,
}

/// 부서 하나의 계산 방법. `rules` 가 비면 네 항목 모두 수기 입력이다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeSetting {
    pub rules: Vec<FeeRule>,
    pub day_sessions: Vec<DaySessions>,
}

// ─────────────────────────────────────────────── 계산 결과

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemCalc {
    pub item_code: String,
    pub item_name: String,
    pub auto: bool,
    /// 지금 기준금액
    pub current: i64,
    /// 계산한 금액. 수기 항목이거나 계산할 수 없으면 `None`
    pub calculated: Option<i64>,
    /// `3,500원 × 8차시 = 28,000원`
    pub formula: String,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeptCalc {
    pub department_id: i64,
    pub dept_label: String,
    pub days: String,
    pub enrollment_count: i64,
    /// 자동 계산 항목이 하나라도 있는가
    pub has_rule: bool,
    pub planned_days: i64,
    pub closed_days: i64,
    pub extra_days: i64,
    /// 실제 수업 횟수 (수업하는 날의 수)
    pub classes: i64,
    /// 실제 총 차시
    pub sessions: i64,
    pub session_list: Vec<SessionDay>,
    pub items: Vec<ItemCalc>,
    pub current_total: i64,
    /// 반영했을 때의 합계 (수기 항목은 지금 금액 그대로)
    pub new_total: i64,
    /// 계산 결과가 지금 기준금액과 다른가 — 재계산이 필요하다는 표시
    pub changed: bool,
    /// 이 부서를 계산할 수 없는 까닭. 있으면 반영 대상이 되지 않는다
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeCalcReport {
    pub workspace_name: String,
    pub start_date: String,
    pub end_date: String,
    pub closures: Vec<Closure>,
    pub rows: Vec<DeptCalc>,
}

/// 반영할 부서와, 사람이 미리보기에서 **본** 금액.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeCalcPick {
    pub department_id: i64,
    pub expected: Vec<Fee>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeCalcResult {
    /// 기준금액이 실제로 바뀐 부서
    pub department_ids: Vec<i64>,
}

// ─────────────────────────────────────────────── 읽고 쓰기

pub fn get(conn: &Connection, department_id: i64) -> AppResult<FeeSetting> {
    let mut st = conn.prepare(
        "SELECT r.item_code, r.unit, r.unit_price FROM dept_fee_rule r
           JOIN cost_item c ON c.code = r.item_code
          WHERE r.department_id = ?1 ORDER BY c.sort_order",
    )?;
    let rules = st
        .query_map(params![department_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter_map(|(item_code, unit, unit_price)| {
            Unit::from_code(&unit).map(|unit| FeeRule { item_code, unit, unit_price })
        })
        .collect();
    let mut st =
        conn.prepare("SELECT day, sessions FROM dept_day_sessions WHERE department_id = ?1")?;
    let mut day_sessions = st
        .query_map(params![department_id], |r| {
            Ok(DaySessions { day: r.get(0)?, sessions: r.get(1)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    day_sessions.sort_by_key(|d| DAY_ORDER.iter().position(|x| *x == d.day));
    Ok(FeeSetting { rules, day_sessions })
}

/// 계산 방법을 통째로 다시 쓴다. 금액은 건드리지 않는다. 바뀐 것이 있으면 이력 한 줄.
pub fn save(conn: &Connection, department_id: i64, setting: &FeeSetting) -> AppResult<()> {
    let items = repo::cost_items(conn)?;
    let before = get(conn, department_id)?;
    for r in &setting.rules {
        let Some(it) = items.iter().find(|i| i.code == r.item_code) else {
            return Err(AppError::invalid("알 수 없는 비용항목입니다."));
        };
        if r.unit_price <= 0 {
            return Err(AppError::invalid(format!(
                "{}: 자동 계산 단가를 1원 이상으로 적어 주세요.",
                it.name
            )));
        }
    }
    for d in &setting.day_sessions {
        if !DAY_ORDER.contains(&d.day.as_str()) {
            return Err(AppError::invalid("알 수 없는 요일입니다."));
        }
        if !(1..=20).contains(&d.sessions) {
            return Err(AppError::invalid(format!("{}요일 차시는 1~20 사이로 적어 주세요.", d.day)));
        }
    }

    conn.execute("DELETE FROM dept_fee_rule WHERE department_id = ?1", params![department_id])?;
    conn.execute("DELETE FROM dept_day_sessions WHERE department_id = ?1", params![department_id])?;
    for r in &setting.rules {
        conn.execute(
            "INSERT INTO dept_fee_rule (department_id, item_code, unit, unit_price)
             VALUES (?1, ?2, ?3, ?4)",
            params![department_id, r.item_code, r.unit.code(), r.unit_price],
        )?;
    }
    for d in &setting.day_sessions {
        conn.execute(
            "INSERT INTO dept_day_sessions (department_id, day, sessions) VALUES (?1, ?2, ?3)",
            params![department_id, d.day, d.sessions],
        )?;
    }

    let after = get(conn, department_id)?;
    if before != after {
        let (year_id, ws): (i64, i64) = conn.query_row(
            "SELECT w.year_id, w.id FROM department d JOIN workspace w ON w.id = d.workspace_id
              WHERE d.id = ?1",
            params![department_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (name, class) = repo::department::name_of(conn, department_id)?;
        repo::change_log::write(
            conn,
            year_id,
            Some(ws),
            repo::change_log::DEPT_RULE_EDIT,
            None,
            Some(department_id),
            &dept_label(&name, &class),
            &setting_text(&items, &before),
            &setting_text(&items, &after),
            "",
        )?;
    }
    Ok(())
}

fn setting_text(items: &[CostItem], s: &FeeSetting) -> String {
    if s.rules.is_empty() && s.day_sessions.is_empty() {
        return "모두 수기 입력".into();
    }
    let days = s
        .day_sessions
        .iter()
        .map(|d| format!("{} {}차시", d.day, d.sessions))
        .collect::<Vec<_>>()
        .join("·");
    let mut parts: Vec<String> = s
        .rules
        .iter()
        .map(|r| {
            let name = items.iter().find(|i| i.code == r.item_code).map(|i| i.name.as_str());
            format!("{} {} {}원", name.unwrap_or(""), r.unit.label(), won(r.unit_price))
        })
        .collect();
    if !days.is_empty() {
        parts.push(days);
    }
    parts.join(" / ")
}

/// 작업공간을 복사할 때 계산 방법을 그대로 옮긴다. 이력은 남기지 않는다(복사 한 줄로 충분).
pub fn copy(conn: &Connection, from: i64, to: i64) -> AppResult<()> {
    conn.execute(
        "INSERT INTO dept_fee_rule (department_id, item_code, unit, unit_price)
         SELECT ?2, item_code, unit, unit_price FROM dept_fee_rule WHERE department_id = ?1",
        params![from, to],
    )?;
    conn.execute(
        "INSERT INTO dept_day_sessions (department_id, day, sessions)
         SELECT ?2, day, sessions FROM dept_day_sessions WHERE department_id = ?1",
        params![from, to],
    )?;
    Ok(())
}

/// 부서와 계산 방법을 한 트랜잭션으로 저장한다. `setting` 이 없으면 계산 방법은 그대로.
pub fn save_department(
    conn: &Connection,
    workspace_id: i64,
    id: Option<i64>,
    input: &DepartmentInput,
    setting: Option<&FeeSetting>,
) -> AppResult<i64> {
    let id = match id {
        Some(id) => {
            repo::department::update(conn, id, input)?;
            id
        }
        None => repo::department::create(conn, workspace_id, input)?,
    };
    if let Some(s) = setting {
        save(conn, id, s)?;
    }
    Ok(id)
}

// ─────────────────────────────────────────────── 계산

/// 단가 하나를 금액으로. 정수로만 셈하고, 1원 미만이 생기면 오류다.
pub(crate) fn amount_of(unit: Unit, price: i64, classes: i64, sessions: i64) -> Result<i64, String> {
    let n = if unit == Unit::PerClass { classes } else { sessions };
    let product = price
        .checked_mul(n)
        .ok_or_else(|| "금액이 너무 큽니다. 단가를 확인해 주세요.".to_string())?;
    if unit != Unit::PerTwoSessions {
        return Ok(product);
    }
    if product % 2 != 0 {
        return Err(format!(
            "2차시당 {}원 × {n}차시 ÷ 2 에서 1원 미만이 생깁니다. 단가를 짝수로 고치거나 1차시당 단가로 바꿔 주세요.",
            won(price)
        ));
    }
    Ok(product / 2)
}

fn formula(unit: Unit, price: i64, classes: i64, sessions: i64, amount: i64) -> String {
    let (p, a) = (won(price), won(amount));
    match unit {
        Unit::PerSession => format!("{p}원 × {sessions}차시 = {a}원"),
        Unit::PerTwoSessions => format!("{p}원 × {sessions}차시 ÷ 2 = {a}원"),
        Unit::PerClass => format!("{p}원 × {classes}회 = {a}원"),
    }
}

/// 요일 칸에서 읽지 못한 요일 글자. `화목` 은 '화'만 읽히므로 그대로 세면 횟수가 모자란다.
fn unread_days(text: &str) -> bool {
    let read = parse_days(text);
    text.replace("요일", "")
        .chars()
        .map(|c| c.to_string())
        .any(|c| DAY_ORDER.contains(&c.as_str()) && !read.contains(&c.as_str()))
}

struct Target<'a> {
    id: i64,
    label: String,
    days: &'a str,
    /// 맞춤형 기본 차시 — 요일별 차시를 적지 않았을 때 대신 쓴다
    custom_sessions: i64,
    fees: &'a [Fee],
    enrollment_count: i64,
}

fn sessions_on(setting: &FeeSetting, custom_sessions: i64, day: &str) -> i64 {
    setting
        .day_sessions
        .iter()
        .find(|d| d.day == day)
        .map(|d| d.sessions)
        .unwrap_or(custom_sessions.max(0))
}

fn reckon(cal: &Calendar, items: &[CostItem], t: &Target, setting: &FeeSetting) -> DeptCalc {
    let day_names = parse_days(t.days);
    let missing: Vec<&str> = day_names
        .iter()
        .copied()
        .filter(|d| sessions_on(setting, t.custom_sessions, d) <= 0)
        .collect();
    let has_rule = !setting.rules.is_empty();

    let (list, planned_days) = custom_fee::session_days(cal, t.id, t.days, &|d| {
        sessions_on(setting, t.custom_sessions, d)
    });
    let classes = list.iter().filter(|s| s.sessions > 0).count() as i64;
    let sessions: i64 = list.iter().map(|s| s.sessions).sum();

    let mut problem = if !has_rule {
        None
    } else if day_names.is_empty() {
        Some("수업 요일이 없습니다.".to_string())
    } else if unread_days(t.days) {
        Some(format!("요일 '{}'을(를) 다 읽지 못했습니다. '화,목'처럼 쉼표로 나눠 적어 주세요.", t.days))
    } else if !missing.is_empty() {
        Some(format!("{}요일의 차시가 없습니다.", missing.join("·")))
    } else {
        None
    };

    let calc: Vec<ItemCalc> = items
        .iter()
        .map(|it| {
            let current = fee_of(t.fees, &it.code);
            let rule = setting.rules.iter().find(|r| r.item_code == it.code);
            let mut out = ItemCalc {
                item_code: it.code.clone(),
                item_name: it.name.clone(),
                auto: rule.is_some(),
                current,
                calculated: None,
                formula: String::new(),
                problem: None,
            };
            let Some(r) = rule else { return out };
            if problem.is_some() {
                return out;
            }
            let result = if r.unit_price <= 0 {
                Err("단가를 적어 주세요.".to_string())
            } else {
                amount_of(r.unit, r.unit_price, classes, sessions)
            };
            match result {
                Ok(a) => {
                    out.calculated = Some(a);
                    out.formula = formula(r.unit, r.unit_price, classes, sessions, a);
                }
                Err(e) => out.problem = Some(e),
            }
            out
        })
        .collect();
    if problem.is_none() {
        problem = calc
            .iter()
            .find_map(|i| i.problem.as_ref().map(|p| format!("{}: {p}", i.item_name)));
    }

    DeptCalc {
        department_id: t.id,
        dept_label: t.label.clone(),
        days: t.days.to_string(),
        enrollment_count: t.enrollment_count,
        has_rule,
        planned_days,
        closed_days: list.iter().filter(|s| s.kind == SessionKind::Closed).count() as i64,
        extra_days: list.iter().filter(|s| s.kind == SessionKind::Extra).count() as i64,
        classes,
        sessions,
        session_list: list,
        current_total: calc.iter().map(|i| i.current).sum(),
        new_total: calc.iter().map(|i| i.calculated.unwrap_or(i.current)).sum(),
        changed: calc.iter().any(|i| i.calculated.is_some_and(|a| a != i.current)),
        items: calc,
        problem,
    }
}

fn fee_of(fees: &[Fee], code: &str) -> i64 {
    fees.iter().find(|f| f.item_code == code).map(|f| f.amount).unwrap_or(0)
}

/// 부서 창에서 저장하기 **전에** 보는 계산. 아무것도 쓰지 않는다.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeDraft {
    pub department_id: Option<i64>,
    pub days: String,
    pub custom_sessions: i64,
    pub fees: Vec<Fee>,
    pub setting: FeeSetting,
}

pub fn draft(conn: &Connection, workspace_id: i64, d: &FeeDraft) -> AppResult<DeptCalc> {
    let cal = custom_fee::calendar(conn, workspace_id)?;
    let t = Target {
        id: d.department_id.unwrap_or(0),
        label: String::new(),
        days: &d.days,
        custom_sessions: d.custom_sessions,
        fees: &d.fees,
        enrollment_count: 0,
    };
    Ok(reckon(&cal, &repo::cost_items(conn)?, &t, &d.setting))
}

/// 이 작업공간의 모든 부서를 셈해 본다. **읽기만 한다.**
pub fn preview(conn: &Connection, workspace_id: i64) -> AppResult<FeeCalcReport> {
    let ws = repo::year::get_workspace(conn, workspace_id)?;
    let cal = custom_fee::calendar(conn, workspace_id)?;
    let items = repo::cost_items(conn)?;
    let mut rows = Vec::new();
    for d in repo::department::list(conn, workspace_id, None)? {
        let t = Target {
            id: d.id,
            label: dept_label(&d.name, &d.class_name),
            days: &d.days,
            custom_sessions: d.custom_sessions,
            fees: &d.fees,
            enrollment_count: d.enrollment_count,
        };
        rows.push(reckon(&cal, &items, &t, &get(conn, d.id)?));
    }
    Ok(FeeCalcReport {
        workspace_name: ws.name,
        start_date: ws.start_date,
        end_date: ws.end_date,
        closures: custom_fee::closures(conn, workspace_id)?,
        rows,
    })
}

/// 고른 부서의 **기준금액**만 계산 결과로 바꾼다. 학생 금액은 바꾸지 않는다.
///
/// 지금 자료로 다시 셈하고, 사람이 미리보기에서 본 금액과 다르면 하나도 바꾸지 않는다 —
/// 그 사이 휴업일이나 단가가 바뀌었다는 뜻이기 때문이다.
pub fn apply(conn: &Connection, workspace_id: i64, picks: &[FeeCalcPick]) -> AppResult<FeeCalcResult> {
    let report = preview(conn, workspace_id)?;
    let items = repo::cost_items(conn)?;
    let year_id = repo::year::get_workspace(conn, workspace_id)?.year_id;
    let mut changed = Vec::new();
    for p in picks {
        let row = report
            .rows
            .iter()
            .find(|r| r.department_id == p.department_id)
            .ok_or_else(|| AppError::not_found("이 작업공간의 부서가 아닙니다."))?;
        if let Some(why) = &row.problem {
            return Err(AppError::invalid(format!("{}: {why}", row.dept_label)));
        }
        let fees: Vec<Fee> = row
            .items
            .iter()
            .filter_map(|i| {
                i.calculated.map(|amount| Fee { item_code: i.item_code.clone(), amount })
            })
            .collect();
        let same = fees.len() == p.expected.len()
            && fees
                .iter()
                .all(|f| p.expected.iter().any(|e| e.item_code == f.item_code && e.amount == f.amount));
        if !same {
            return Err(AppError::invalid(format!(
                "{}: 미리보기 뒤에 일정이나 단가가 바뀌었습니다. 다시 계산해 확인해 주세요.",
                row.dept_label
            )));
        }
        if !row.changed {
            continue;
        }
        let before = repo::department::fees_of(conn, p.department_id)?;
        repo::department::save_fees(conn, p.department_id, &fees)?;
        let after = repo::department::fees_of(conn, p.department_id)?;
        repo::change_log::write(
            conn,
            year_id,
            Some(workspace_id),
            repo::change_log::DEPT_FEE_EDIT,
            None,
            Some(p.department_id),
            &row.dept_label,
            &repo::enrollment::fees_text(&items, &before),
            &repo::enrollment::fees_text(&items, &after),
            &format!("수강료 일괄 계산 ({}회 · {}차시)", row.classes, row.sessions),
        )?;
        changed.push(p.department_id);
    }
    Ok(FeeCalcResult { department_ids: changed })
}

// ─────────────────────────────────────────────── 이전 작업공간 설정 가져오기

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ImportStatus {
    /// 가져올 수 있다
    Ready,
    /// 가져올 수 있지만 이미 설정이 있다 (고르면 바꾼다)
    HasSetting,
    /// 대응 부서에 자동 계산 설정이 없다
    SourceManual,
    /// 이전 작업공간에 같은 부서가 없다
    NoMatch,
    /// 이름이 겹쳐 어느 부서인지 정할 수 없다
    Ambiguous,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRow {
    pub department_id: i64,
    pub dept_label: String,
    pub status: ImportStatus,
    /// 가져올 설정을 글로 (`강사료 1차시당 3,500원 / 화 1차시`)
    pub source_text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub source_id: Option<i64>,
    /// 고를 수 있는 앞선 작업공간. 가까운 것부터
    pub candidates: Vec<(i64, String)>,
    pub rows: Vec<ImportRow>,
}

/// 앞 작업공간에서 대응 부서를 찾는다. `(부서명, 반명)`이 **정확히 하나** 맞을 때만 잇는다.
/// 이어 붙인 이름표만 같고 나뉜 자리가 다르면(`로봇` `과학A`) 사람이 정해야 한다.
fn match_dept(list: &[crate::model::Department], name: &str, class: &str) -> Result<i64, ImportStatus> {
    let label = |n: &str, c: &str| dept_label(n.trim(), c.trim());
    let same: Vec<_> = list
        .iter()
        .filter(|d| label(&d.name, &d.class_name) == label(name, class))
        .collect();
    match same.as_slice() {
        [] => Err(ImportStatus::NoMatch),
        [d] if d.name.trim() == name.trim() && d.class_name.trim() == class.trim() => Ok(d.id),
        _ => Err(ImportStatus::Ambiguous),
    }
}

fn candidates(conn: &Connection, ws: &Workspace) -> AppResult<Vec<(i64, String)>> {
    let mut v: Vec<(i64, String)> = repo::year::workspaces_before(conn, ws)?
        .into_iter()
        .map(|w| (w.id, w.name))
        .collect();
    v.reverse();
    Ok(v)
}

/// 가져올 설정 — 요일별 차시는 **지금 부서의 요일**에 맞춘다. 지금 요일이 비어 있으면
/// 앞 작업공간의 요일을 함께 가져온다. 이전에 없던 요일의 차시는 짐작하지 않고 비워 둔다.
fn plan(
    conn: &Connection,
    target_days: &str,
    src: &crate::model::Department,
) -> AppResult<(FeeSetting, Option<String>)> {
    let from = get(conn, src.id)?;
    let take_days = parse_days(target_days).is_empty() && !src.days.trim().is_empty();
    let days = if take_days { src.days.as_str() } else { target_days };
    let src_days = parse_days(&src.days);
    let day_sessions = parse_days(days)
        .into_iter()
        .filter(|d| src_days.contains(d))
        .filter_map(|d| {
            let n = sessions_on(&from, src.custom_sessions, d);
            (n > 0).then(|| DaySessions { day: d.to_string(), sessions: n })
        })
        .collect();
    Ok((
        FeeSetting { rules: from.rules, day_sessions },
        take_days.then(|| src.days.clone()),
    ))
}

pub fn import_preview(conn: &Connection, workspace_id: i64, source_id: Option<i64>) -> AppResult<ImportPreview> {
    let ws = repo::year::get_workspace(conn, workspace_id)?;
    let candidates = candidates(conn, &ws)?;
    let source_id = match source_id {
        Some(id) if candidates.iter().any(|c| c.0 == id) => Some(id),
        Some(_) => {
            return Err(AppError::invalid("같은 학년도의 앞선 작업공간에서만 가져올 수 있습니다."))
        }
        None => candidates.first().map(|c| c.0),
    };
    let mut rows = Vec::new();
    if let Some(sid) = source_id {
        let items = repo::cost_items(conn)?;
        let source = repo::department::list(conn, sid, None)?;
        for d in repo::department::list(conn, workspace_id, None)? {
            let mut source_text = String::new();
            let status = match match_dept(&source, &d.name, &d.class_name) {
                Err(s) => s,
                Ok(id) => {
                    let src = source.iter().find(|x| x.id == id).expect("방금 찾았다");
                    let (setting, _) = plan(conn, &d.days, src)?;
                    if setting.rules.is_empty() {
                        ImportStatus::SourceManual
                    } else {
                        source_text = setting_text(&items, &setting);
                        if get(conn, d.id)?.rules.is_empty() {
                            ImportStatus::Ready
                        } else {
                            ImportStatus::HasSetting
                        }
                    }
                }
            };
            rows.push(ImportRow {
                department_id: d.id,
                dept_label: dept_label(&d.name, &d.class_name),
                status,
                source_text,
            });
        }
    }
    Ok(ImportPreview { source_id, candidates, rows })
}

/// 고른 부서에 계산 **방법**만 가져온다. 금액은 가져오지도, 바꾸지도 않는다.
pub fn import(conn: &Connection, workspace_id: i64, source_id: i64, department_ids: &[i64]) -> AppResult<i64> {
    let p = import_preview(conn, workspace_id, Some(source_id))?;
    let source = repo::department::list(conn, source_id, None)?;
    let targets: HashMap<i64, crate::model::Department> = repo::department::list(conn, workspace_id, None)?
        .into_iter()
        .map(|d| (d.id, d))
        .collect();
    let mut n = 0;
    for id in department_ids {
        let ok = p.rows.iter().any(|r| {
            r.department_id == *id
                && matches!(r.status, ImportStatus::Ready | ImportStatus::HasSetting)
        });
        let (true, Some(d)) = (ok, targets.get(id)) else {
            return Err(AppError::invalid("설정을 가져올 수 없는 부서가 섞여 있습니다."));
        };
        let src_id = match_dept(&source, &d.name, &d.class_name)
            .map_err(|_| AppError::invalid("대응하는 부서를 찾지 못했습니다."))?;
        let src = source.iter().find(|x| x.id == src_id).expect("방금 찾았다");
        let (setting, days) = plan(conn, &d.days, src)?;
        if let Some(days) = days {
            conn.execute("UPDATE department SET days = ?2 WHERE id = ?1", params![id, days])?;
        }
        save(conn, *id, &setting)?;
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
#[path = "fee_rule_tests.rs"]
mod tests;
