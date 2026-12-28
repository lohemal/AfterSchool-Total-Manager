//! 대시보드 — 같은 학년도의 앞선 작업공간들과 견준 수강 현황.
//!
//! 저장해 두는 통계가 없다. 열 때마다 `enrollment`에서 다시 센다. 정산과도
//! 무관하다 — 취소한 학생에게 금액이 남아 있어도 수강중으로 보지 않는다.
//!
//! 요약 표 · 상세 명단 · Excel 은 **같은 함수(`analyze`)** 의 결과를 나눠 쓴다. 따로
//! 세면 언젠가 표의 숫자와 명단의 줄 수가 갈린다.
//!
//! 증감 · 신규 · 종료는 고른 작업공간 가운데 **가장 오래된 것과 지금 것**만 견준다.
//! 사이의 움직임은 `changed` 와 기간별 이력(`DashHistory`)이 알려 준다.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::model::Workspace;
use crate::repo::enrollment::dept_label;
use crate::repo::year;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashWorkspace {
    pub id: i64,
    pub name: String,
    /// 화면과 Excel 에 쓰는 이름. 이름이 같은 작업공간이 있으면 기간을 덧붙인다.
    pub label: String,
    pub start_date: String,
    pub end_date: String,
}

fn shown(list: &[Workspace]) -> Vec<DashWorkspace> {
    list.iter()
        .map(|w| {
            let twin = list.iter().any(|o| o.id != w.id && o.name.trim() == w.name.trim());
            DashWorkspace {
                id: w.id,
                name: w.name.clone(),
                label: if twin {
                    format!("{} ({}~{})", w.name, w.start_date, w.end_date)
                } else {
                    w.name.clone()
                },
                start_date: w.start_date.clone(),
                end_date: w.end_date.clone(),
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashTotals {
    /// 실수강 학생 수 — 학생 id로 중복을 뺀 값
    pub students: i64,
    /// 수강 건수 — 수강중 등록 하나를 1로 센 값
    pub enrollments: i64,
    /// 운영 부서 — 수강생이 0명이어도 센다
    pub departments: i64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DashDeptStatus {
    /// 고른 작업공간에 모두 있다 (0명이어도 있다고 본다)
    Both,
    /// 최초·현재에는 있고 사이에 없는 때가 있다
    Paused,
    /// 최초에는 없고 현재에 있다
    CurrentOnly,
    /// 최초에는 있고 현재에 없다
    PreviousOnly,
    /// 최초·현재에는 없고 사이에만 있다
    MiddleOnly,
    /// 표시명은 같은데 어느 부서끼리 짝인지 정할 수 없다. 잇지 않는다.
    Check,
}

impl DashDeptStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "계속 운영",
            Self::Paused => "중간 미운영",
            Self::CurrentOnly => "신규 개설",
            Self::PreviousOnly => "현재 미운영",
            Self::MiddleOnly => "중간만 운영",
            Self::Check => "확인 필요",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashDeptRow {
    /// 이 줄을 가리키는 번호 — 이 줄에 든 부서 가운데 가장 최근 것의 id.
    /// 부서 하나는 한 줄에만 들어가므로 겹치지 않는다.
    pub key: i64,
    pub label: String,
    pub status: DashDeptStatus,
    /// 작업공간 차례대로의 인원. 그때 부서가 없었으면 비운다(0명과 다르다).
    pub counts: Vec<Option<i64>>,
    /// 견줄 작업공간이 없거나 `CHECK` 이면 넷 다 비운다. 없던 부서는 0명으로 셈한다.
    pub delta: Option<i64>,
    pub new_count: Option<i64>,
    pub ended_count: Option<i64>,
    pub kept_count: Option<i64>,
    /// 고른 기간 어디에서든 인원·구성원·운영 여부가 달라졌거나 확인이 필요하다
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashCompare {
    /// 견준 작업공간들(날짜순). 마지막이 늘 현재 작업공간이다.
    pub periods: Vec<DashWorkspace>,
    /// `periods` 와 같은 차례
    pub totals: Vec<DashTotals>,
    /// 견줄 수 있는 작업공간 — 같은 학년도에서 현재보다 앞선 것 (날짜순)
    pub candidates: Vec<DashWorkspace>,
    /// 부서 기본 순서(부서명·반명)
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
    /// 여러 작업공간의 명단을 합친 뒤에도 같은 차례로 놓기 위한 값
    #[serde(skip)]
    class_sort: String,
}

impl DashStudent {
    fn order(&self) -> (i64, &str, &str, i64, i64) {
        (self.grade, &self.class_sort, &self.class_no, self.student_no, self.id)
    }
}

/// 고른 기간에 나타난 수강 모양. 어떤 모양이든 꼭 하나에 든다.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DashPattern {
    /// 전체 기간 계속
    All,
    New,
    Ended,
    /// 듣다가 쉰 뒤 다시 들었다 — 처음·끝이 어떻든 이것이 먼저다
    Resumed,
    /// 이어서 들었지만 최초에도 현재에도 듣지 않는다
    Middle,
}

impl DashPattern {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "전체 기간 계속",
            Self::New => "신규 수강",
            Self::Ended => "수강 종료",
            Self::Resumed => "중단 후 재수강",
            Self::Middle => "중간 기간에만",
        }
    }

    /// 한 번은 들은 학생이어야 한다.
    pub(crate) fn of(attended: &[bool]) -> Self {
        let first = attended.iter().position(|x| *x).unwrap_or(0);
        let last = attended.iter().rposition(|x| *x).unwrap_or(0);
        if attended[first..=last].iter().any(|x| !x) {
            return Self::Resumed;
        }
        match (first == 0, last + 1 == attended.len()) {
            (true, true) => Self::All,
            (false, true) => Self::New,
            (true, false) => Self::Ended,
            (false, false) => Self::Middle,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashHistory {
    pub student: DashStudent,
    /// `periods` 와 같은 차례
    pub attended: Vec<bool>,
    pub pattern: DashPattern,
}

/// 부서 한 줄과 그 명단.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashLine {
    pub row: DashDeptRow,
    pub new_students: Vec<DashStudent>,
    pub ended_students: Vec<DashStudent>,
    pub kept_students: Vec<DashStudent>,
    /// 한 번이라도 들은 학생 모두
    pub history: Vec<DashHistory>,
    /// 견주지 않을 때(`CHECK` 이거나 견줄 작업공간이 없을 때)의 수강생 그대로.
    /// 이때 위의 네 명단은 비어 있다.
    pub roster: Vec<DashStudent>,
    /// 정렬용 (부서명, 반명)
    #[serde(skip)]
    order: (String, String),
    #[serde(skip)]
    ids: Vec<Option<i64>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashDeptDetail {
    pub periods: Vec<DashWorkspace>,
    #[serde(flatten)]
    pub line: DashLine,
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
        "SELECT e.department_id, s.id, s.grade, s.class_no, s.student_no, s.name, s.class_sort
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
                    class_sort: r.get(6)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let totals = DashTotals {
        students: rows.iter().map(|(_, s)| s.id).collect::<HashSet<_>>().len() as i64,
        enrollments: rows.len() as i64,
        departments: depts.len() as i64,
    };
    for (dept, s) in rows {
        if let Some(&i) = at.get(&dept) {
            depts[i].students.push(s);
        }
    }
    Ok(Side { totals, depts })
}

/// 작업공간 차례대로 놓은 같은 부서. 하나는 반드시 있다.
fn line(depts: &[Option<&Dept>], check: bool) -> DashLine {
    let shown = depts.iter().rev().flatten().next().expect("한 곳에는 반드시 있다");
    let (first, last) = (depts[0], depts[depts.len() - 1]);
    let compared = depts.len() > 1 && !check;

    let status = match (check, first, last) {
        (true, ..) => DashDeptStatus::Check,
        (_, Some(_), Some(_)) if depts.iter().all(Option::is_some) => DashDeptStatus::Both,
        (_, Some(_), Some(_)) => DashDeptStatus::Paused,
        (_, None, Some(_)) => DashDeptStatus::CurrentOnly,
        (_, Some(_), None) => DashDeptStatus::PreviousOnly,
        (_, None, None) => DashDeptStatus::MiddleOnly,
    };

    let sets: Vec<HashSet<i64>> = depts
        .iter()
        .map(|d| d.map_or_else(HashSet::new, |d| d.students.iter().map(|s| s.id).collect()))
        .collect();
    let (mut new, mut ended, mut kept) = (vec![], vec![], vec![]);
    let (mut history, mut roster) = (vec![], vec![]);
    if compared {
        let (before, after) = (&sets[0], &sets[sets.len() - 1]);
        for s in last.map_or(&[][..], |d| &d.students) {
            if before.contains(&s.id) { &mut kept } else { &mut new }.push(s.clone());
        }
        ended.extend(
            first
                .map_or(&[][..], |d| &d.students)
                .iter()
                .filter(|s| !after.contains(&s.id))
                .cloned(),
        );

        let mut seen = HashSet::new();
        for s in depts.iter().flatten().flat_map(|d| &d.students) {
            if seen.insert(s.id) {
                let attended: Vec<bool> = sets.iter().map(|x| x.contains(&s.id)).collect();
                history.push(DashHistory {
                    student: s.clone(),
                    pattern: DashPattern::of(&attended),
                    attended,
                });
            }
        }
        history.sort_by(|a, b| a.student.order().cmp(&b.student.order()));
    } else {
        roster.extend(shown.students.iter().cloned());
    }

    let count = |v: &[DashStudent]| compared.then_some(v.len() as i64);
    DashLine {
        row: DashDeptRow {
            key: shown.id,
            label: dept_label(&shown.name, &shown.class_name),
            status,
            counts: depts.iter().map(|d| d.map(|d| d.students.len() as i64)).collect(),
            delta: compared.then(|| new.len() as i64 - ended.len() as i64),
            new_count: count(&new),
            ended_count: count(&ended),
            kept_count: count(&kept),
            changed: status != DashDeptStatus::Both || sets.windows(2).any(|w| w[0] != w[1]),
        },
        new_students: new,
        ended_students: ended,
        kept_students: kept,
        history,
        roster,
        order: (shown.name.clone(), shown.class_name.clone()),
        ids: depts.iter().rev().map(|d| d.map(|d| d.id)).collect(),
    }
}

/// 작업공간들의 부서를 짝짓는다.
///
/// 작업공간을 넘는 부서 연결 번호가 없어 `(부서명, 반명)`이 정확히 같을 때만
/// 잇는다(앞뒤 빈칸은 뺀다). 이름이 비슷하다고 잇지 않는다.
///
/// 표시명이 같은 부서끼리 먼저 모은다. `로봇과학`+`A` 와 `로봇과학A`+`` 처럼
/// 나누어 적은 방식만 다르면 화면에서는 같은 부서로 보이는데 같은 부서인지는 알
/// 수 없다. 그 표시명을 쓰는 작업공간들의 부서가 서로 딱 떨어지지 않으면 묶음
/// 모두를 `CHECK` 로 둔다. 한 작업공간에만 있는 묶음은 헷갈릴 짝이 없다.
fn lines(sides: &[Side]) -> Vec<DashLine> {
    let mut groups: BTreeMap<String, Vec<Vec<&Dept>>> = BTreeMap::new();
    for (i, side) in sides.iter().enumerate() {
        for d in &side.depts {
            let (n, c) = d.key();
            groups
                .entry(dept_label(n, c))
                .or_insert_with(|| vec![Vec::new(); sides.len()])[i]
                .push(d);
        }
    }

    let mut out = Vec::new();
    for group in groups.values() {
        let used: Vec<&Vec<&Dept>> = group.iter().filter(|v| !v.is_empty()).collect();
        let keys = |v: &[&Dept]| -> HashSet<(String, String)> {
            v.iter().map(|d| (d.key().0.to_string(), d.key().1.to_string())).collect()
        };
        let base = keys(used[0]);
        let clear = used.iter().all(|v| v.len() == base.len() && keys(v) == base);

        if clear {
            for one in used[0] {
                let same: Vec<Option<&Dept>> = group
                    .iter()
                    .map(|v| v.iter().find(|d| d.key() == one.key()).copied())
                    .collect();
                out.push(line(&same, false));
            }
        } else {
            for (i, v) in group.iter().enumerate() {
                for d in v {
                    let mut alone = vec![None; group.len()];
                    alone[i] = Some(*d);
                    out.push(line(&alone, used.len() > 1));
                }
            }
        }
    }
    out.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.ids.cmp(&b.ids)));
    out
}

/// 요약 · 상세 · Excel 이 함께 쓰는 집계.
pub struct Analysis {
    pub periods: Vec<DashWorkspace>,
    pub totals: Vec<DashTotals>,
    pub candidates: Vec<DashWorkspace>,
    pub lines: Vec<DashLine>,
}

/// `compare_ids` 가 `None` 이면 날짜상 바로 앞 작업공간과 견주고, 빈 목록이면
/// 견주지 않는다. 받은 차례와 상관없이 날짜순으로 놓고 겹친 것은 하나로 본다.
pub fn analyze(
    conn: &Connection,
    workspace_id: i64,
    compare_ids: Option<&[i64]>,
) -> AppResult<Analysis> {
    let ws = year::get_workspace(conn, workspace_id)?;
    let before = year::workspaces_before(conn, &ws)?;
    let mut picked: Vec<Workspace> = match compare_ids {
        None => before.last().cloned().into_iter().collect(),
        Some(ids) => {
            for id in ids {
                if before.iter().any(|b| b.id == *id) {
                    continue;
                }
                let other = year::get_workspace(conn, *id)?;
                return Err(AppError::invalid(if other.year_id != ws.year_id {
                    "같은 학년도의 작업공간끼리만 비교할 수 있습니다."
                } else {
                    "현재 작업공간보다 앞선 작업공간만 비교할 수 있습니다."
                }));
            }
            before.iter().filter(|b| ids.contains(&b.id)).cloned().collect()
        }
    };
    picked.push(ws);

    let sides = picked.iter().map(|w| load(conn, w.id)).collect::<AppResult<Vec<_>>>()?;
    Ok(Analysis {
        periods: shown(&picked),
        candidates: shown(&before),
        lines: lines(&sides),
        totals: sides.into_iter().map(|s| s.totals).collect(),
    })
}

pub fn compare(
    conn: &Connection,
    workspace_id: i64,
    compare_ids: Option<&[i64]>,
) -> AppResult<DashCompare> {
    let a = analyze(conn, workspace_id, compare_ids)?;
    Ok(DashCompare {
        periods: a.periods,
        totals: a.totals,
        candidates: a.candidates,
        rows: a.lines.into_iter().map(|l| l.row).collect(),
    })
}

pub(crate) fn stale() -> AppError {
    AppError::not_found("부서 자료가 바뀌었습니다. 대시보드를 다시 열어 주세요.")
}

/// 표 한 줄의 명단. 줄은 `DashDeptRow::key` 로 가리킨다.
pub fn dept_detail(
    conn: &Connection,
    workspace_id: i64,
    compare_ids: &[i64],
    key: i64,
) -> AppResult<DashDeptDetail> {
    let a = analyze(conn, workspace_id, Some(compare_ids))?;
    Ok(DashDeptDetail {
        periods: a.periods,
        line: a.lines.into_iter().find(|l| l.row.key == key).ok_or_else(stale)?,
    })
}
