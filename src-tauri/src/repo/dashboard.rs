//! 대시보드 — 다른 작업공간과 견준 수강 현황.
//!
//! 저장해 두는 통계가 없다. 열 때마다 `enrollment`에서 다시 센다. 정산과도
//! 무관하다 — 취소한 학생에게 금액이 남아 있어도 수강중으로 보지 않는다.
//!
//! 요약 표와 상세 명단은 **같은 함수(`pairs`)** 의 결과를 나눠 쓴다. 따로 세면
//! 언젠가 표의 숫자와 명단의 줄 수가 갈린다.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::model::Workspace;
use crate::repo::enrollment::dept_label;
use crate::repo::year;

/// 견줄 수 있는 작업공간 (이름과 기간만).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashWorkspace {
    pub id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
}

impl From<&Workspace> for DashWorkspace {
    fn from(w: &Workspace) -> Self {
        Self {
            id: w.id,
            name: w.name.clone(),
            start_date: w.start_date.clone(),
            end_date: w.end_date.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashTotals {
    /// 실수강 학생 수 — 학생 id로 중복을 뺀 값
    pub students: i64,
    /// 수강 건수 — 수강중 등록 하나를 1로 센 값
    pub enrollments: i64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DashDeptStatus {
    /// 두 작업공간에 모두 있다 (0명이어도 있다고 본다)
    Both,
    CurrentOnly,
    PreviousOnly,
    /// 표시명은 같은데 어느 부서끼리 짝인지 정할 수 없다. 잇지 않는다.
    Check,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashDeptRow {
    pub previous_department_id: Option<i64>,
    pub current_department_id: Option<i64>,
    pub label: String,
    pub status: DashDeptStatus,
    pub previous_count: i64,
    pub current_count: i64,
    /// `CHECK` 이면 견줄 짝이 없으므로 셋 다 비운다
    pub new_count: Option<i64>,
    pub ended_count: Option<i64>,
    pub kept_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashCompare {
    pub workspace: DashWorkspace,
    /// 견줄 대상. 직전 작업공간이 없고 고르지도 않았으면 비어 있다.
    pub compare: Option<DashWorkspace>,
    /// 고른 대상이 현재보다 **뒤** 작업공간인가
    pub compare_is_later: bool,
    /// 같은 학년도의 다른 작업공간 (날짜순)
    pub candidates: Vec<DashWorkspace>,
    pub current: DashTotals,
    pub previous: Option<DashTotals>,
    /// 부서 기본 순서(부서명·반명). 견줄 대상이 없으면 비어 있다.
    pub rows: Vec<DashDeptRow>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashStudent {
    pub id: i64,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashDeptDetail {
    pub workspace: DashWorkspace,
    pub compare: DashWorkspace,
    pub row: DashDeptRow,
    pub new_students: Vec<DashStudent>,
    pub ended_students: Vec<DashStudent>,
    pub kept_students: Vec<DashStudent>,
    /// `CHECK` 일 때만 — 견주지 않은 그 부서의 수강생 그대로
    pub unmatched_students: Vec<DashStudent>,
}

struct Dept {
    id: i64,
    name: String,
    class_name: String,
    students: Vec<DashStudent>,
}

impl Dept {
    fn key(&self) -> (&str, &str) {
        (self.name.trim(), self.class_name.trim())
    }
}

/// 한 작업공간의 부서와 수강중 학생.
struct Side {
    totals: DashTotals,
    depts: Vec<Dept>,
}

fn load(conn: &Connection, workspace_id: i64) -> AppResult<Side> {
    let mut st = conn.prepare(
        "SELECT id, name, class_name FROM department
          WHERE workspace_id = ?1 ORDER BY name, class_name, id",
    )?;
    let mut depts = st
        .query_map(params![workspace_id], |r| {
            Ok(Dept {
                id: r.get(0)?,
                name: r.get(1)?,
                class_name: r.get(2)?,
                students: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let at: HashMap<i64, usize> = depts.iter().enumerate().map(|(i, d)| (d.id, i)).collect();

    let mut st = conn.prepare(
        "SELECT e.department_id, s.id, s.grade, s.class_no, s.student_no, s.name
           FROM enrollment e
           JOIN student s ON s.id = e.student_id
          WHERE e.workspace_id = ?1 AND e.status = 'ACTIVE'
          ORDER BY s.grade, s.class_sort, s.class_no, s.student_no, s.id",
    )?;
    let rows = st
        .query_map(params![workspace_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                DashStudent {
                    id: r.get(1)?,
                    grade: r.get(2)?,
                    class_no: r.get(3)?,
                    student_no: r.get(4)?,
                    name: r.get(5)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let totals = DashTotals {
        students: rows.iter().map(|(_, s)| s.id).collect::<HashSet<_>>().len() as i64,
        enrollments: rows.len() as i64,
    };
    for (dept, s) in rows {
        if let Some(&i) = at.get(&dept) {
            depts[i].students.push(s);
        }
    }
    Ok(Side { totals, depts })
}

/// 부서 한 줄의 비교 결과. 요약과 상세가 모두 여기서 나온다.
struct Pair {
    row: DashDeptRow,
    /// 정렬용 (부서명, 반명)
    order: (String, String),
    new: Vec<DashStudent>,
    ended: Vec<DashStudent>,
    kept: Vec<DashStudent>,
    unmatched: Vec<DashStudent>,
}

fn pair(prev: Option<&Dept>, cur: Option<&Dept>, check: bool) -> Pair {
    let shown = cur.or(prev).expect("한쪽은 반드시 있다");
    let before: &[DashStudent] = prev.map_or(&[], |d| &d.students);
    let after: &[DashStudent] = cur.map_or(&[], |d| &d.students);

    let (mut new, mut ended, mut kept, mut unmatched) = (vec![], vec![], vec![], vec![]);
    if check {
        unmatched.extend(before.iter().chain(after).cloned());
    } else {
        let before_ids: HashSet<i64> = before.iter().map(|s| s.id).collect();
        let after_ids: HashSet<i64> = after.iter().map(|s| s.id).collect();
        for s in after {
            if before_ids.contains(&s.id) { &mut kept } else { &mut new }.push(s.clone());
        }
        ended.extend(before.iter().filter(|s| !after_ids.contains(&s.id)).cloned());
    }

    let count = |v: &[DashStudent]| (!check).then_some(v.len() as i64);
    Pair {
        row: DashDeptRow {
            previous_department_id: prev.map(|d| d.id),
            current_department_id: cur.map(|d| d.id),
            label: dept_label(&shown.name, &shown.class_name),
            status: match (check, prev, cur) {
                (true, ..) => DashDeptStatus::Check,
                (_, Some(_), Some(_)) => DashDeptStatus::Both,
                (_, None, _) => DashDeptStatus::CurrentOnly,
                (_, _, None) => DashDeptStatus::PreviousOnly,
            },
            previous_count: before.len() as i64,
            current_count: after.len() as i64,
            new_count: count(&new),
            ended_count: count(&ended),
            kept_count: count(&kept),
        },
        order: (shown.name.clone(), shown.class_name.clone()),
        new,
        ended,
        kept,
        unmatched,
    }
}

/// 두 작업공간의 부서를 짝짓는다.
///
/// 작업공간을 넘는 부서 연결 번호가 없어 `(부서명, 반명)`이 정확히 같을 때만
/// 잇는다(앞뒤 빈칸은 뺀다). 이름이 비슷하다고 잇지 않는다.
///
/// 표시명이 같은 부서끼리 먼저 모은다. `로봇과학`+`A` 와 `로봇과학A`+`` 처럼
/// 나누어 적은 방식만 다르면 화면에서는 같은 부서로 보이는데 같은 부서인지는 알
/// 수 없다. 양쪽의 짝이 하나씩 딱 떨어지지 않으면 그 묶음은 모두 `CHECK` 로 둔다.
fn pairs(prev: &Side, cur: &Side) -> Vec<Pair> {
    let mut groups: BTreeMap<String, (Vec<&Dept>, Vec<&Dept>)> = BTreeMap::new();
    let label = |d: &Dept| {
        let (n, c) = d.key();
        dept_label(n, c)
    };
    for d in &prev.depts {
        groups.entry(label(d)).or_default().0.push(d);
    }
    for d in &cur.depts {
        groups.entry(label(d)).or_default().1.push(d);
    }

    let mut out = Vec::new();
    for (before, after) in groups.values() {
        let before_keys: HashSet<_> = before.iter().map(|d| d.key()).collect();
        let after_keys: HashSet<_> = after.iter().map(|d| d.key()).collect();
        let one_side = before.is_empty() || after.is_empty();
        let clear = before_keys == after_keys
            && before_keys.len() == before.len()
            && after_keys.len() == after.len();

        if clear {
            for c in after {
                let p = before.iter().find(|p| p.key() == c.key()).copied();
                out.push(pair(p, Some(c), false));
            }
        } else {
            out.extend(before.iter().map(|p| pair(Some(p), None, !one_side)));
            out.extend(after.iter().map(|c| pair(None, Some(c), !one_side)));
        }
    }
    out.sort_by(|a, b| {
        let id = |p: &Pair| (p.row.current_department_id, p.row.previous_department_id);
        a.order.cmp(&b.order).then_with(|| id(a).cmp(&id(b)))
    });
    out
}

/// 견줄 작업공간을 확인한다. 같은 학년도의 **다른** 작업공간이어야 한다.
fn compare_target(conn: &Connection, ws: &Workspace, compare_id: i64) -> AppResult<Workspace> {
    if compare_id == ws.id {
        return Err(AppError::invalid("같은 작업공간끼리는 비교할 수 없습니다."));
    }
    let other = year::get_workspace(conn, compare_id)?;
    if other.year_id != ws.year_id {
        return Err(AppError::invalid(
            "같은 학년도의 작업공간끼리만 비교할 수 있습니다.",
        ));
    }
    Ok(other)
}

pub fn compare(
    conn: &Connection,
    workspace_id: i64,
    compare_id: Option<i64>,
) -> AppResult<DashCompare> {
    let ws = year::get_workspace(conn, workspace_id)?;
    let before = year::workspaces_before(conn, &ws)?;
    let target = match compare_id {
        Some(id) => Some(compare_target(conn, &ws, id)?),
        None => before.last().cloned(),
    };

    let cur = load(conn, ws.id)?;
    let prev = match &target {
        Some(t) => Some(load(conn, t.id)?),
        None => None,
    };
    Ok(DashCompare {
        workspace: (&ws).into(),
        compare_is_later: target
            .as_ref()
            .is_some_and(|t| before.iter().all(|b| b.id != t.id)),
        compare: target.as_ref().map(Into::into),
        candidates: year::list_workspaces(conn, ws.year_id)?
            .iter()
            .filter(|w| w.id != ws.id)
            .map(Into::into)
            .collect(),
        rows: prev
            .as_ref()
            .map(|p| pairs(p, &cur).into_iter().map(|x| x.row).collect())
            .unwrap_or_default(),
        previous: prev.map(|p| p.totals),
        current: cur.totals,
    })
}

/// 표 한 줄의 명단. 줄은 두 부서 id로 가리킨다.
pub fn dept_detail(
    conn: &Connection,
    workspace_id: i64,
    compare_id: i64,
    previous_department_id: Option<i64>,
    current_department_id: Option<i64>,
) -> AppResult<DashDeptDetail> {
    let ws = year::get_workspace(conn, workspace_id)?;
    let target = compare_target(conn, &ws, compare_id)?;
    let found = pairs(&load(conn, target.id)?, &load(conn, ws.id)?)
        .into_iter()
        .find(|p| {
            p.row.previous_department_id == previous_department_id
                && p.row.current_department_id == current_department_id
        })
        .ok_or_else(|| {
            AppError::not_found("부서 자료가 바뀌었습니다. 대시보드를 다시 열어 주세요.")
        })?;
    Ok(DashDeptDetail {
        workspace: (&ws).into(),
        compare: (&target).into(),
        row: found.row,
        new_students: found.new,
        ended_students: found.ended,
        kept_students: found.kept,
        unmatched_students: found.unmatched,
    })
}
