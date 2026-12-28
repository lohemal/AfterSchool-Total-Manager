//! 대시보드 비교 Excel (v0.1.16).
//!
//! **이 파일은 세지 않는다.** 화면과 같은 `repo::dashboard::analyze` 의 결과를 쓰기만
//! 한다. 학생 명단은 고른 때에만 넣고, 연락처는 어느 때에도 넣지 않는다(집계
//! 자료에 연락처가 아예 없다).

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use rust_xlsxwriter::{Color, Format, Workbook, Worksheet};
use serde::Deserialize;

use crate::error::AppResult;
use crate::excel::write::{self, Styles};
use crate::excel::{done, ExportResult};
use crate::repo::dashboard::{self, Analysis, DashDeptStatus, DashLine, DashStudent};

/// 화면에 보이는 줄만 낼 때.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashFilter {
    /// 보이는 차례대로의 `DashDeptRow::key`
    pub keys: Vec<i64>,
    /// 시트에 적어 둘 조건 — 예: `부서명 검색 ‘로봇’`
    pub condition: String,
}

const NONE: &str = "—";

pub fn export(
    conn: &Connection,
    workspace_id: i64,
    compare_ids: &[i64],
    with_students: bool,
    filter: Option<&DashFilter>,
    dir: &Path,
) -> AppResult<ExportResult> {
    let a = dashboard::analyze(conn, workspace_id, Some(compare_ids))?;
    let lines: Vec<&DashLine> = match filter {
        None => a.lines.iter().collect(),
        // 화면을 연 뒤 자료가 바뀌어 없어진 줄이 있으면 조용히 빼지 않고 알린다
        Some(f) => f
            .keys
            .iter()
            .map(|k| a.lines.iter().find(|l| l.row.key == *k).ok_or_else(dashboard::stale))
            .collect::<AppResult<_>>()?,
    };

    let many = a.periods.len() > 1;
    let base = if many {
        format!(
            "증감 기준: {} → {}",
            a.periods[0].label,
            a.periods[a.periods.len() - 1].label
        )
    } else {
        format!("{} 현황 (비교 작업공간 없음)", a.periods[0].label)
    };
    let scope = match filter {
        None => format!("출력 범위: 전체 부서 {}개", a.lines.len()),
        Some(f) => format!(
            "출력 범위: 현재 검색·필터 결과 {}개 (전체 {}개 중) · 조건: {}",
            lines.len(),
            a.lines.len(),
            f.condition
        ),
    };

    let s = Look::new();
    let mut book = Workbook::new();
    totals_sheet(book.add_worksheet(), &s, &a, &base)?;
    depts_sheet(book.add_worksheet(), &s, &a, &lines, &[&base, &scope])?;
    if with_students {
        if many {
            moves_sheet(book.add_worksheet(), &s, &lines, &[&base, &scope])?;
        }
        history_sheet(book.add_worksheet(), &s, &a, &lines, &[&base, &scope])?;
    }

    std::fs::create_dir_all(dir)?;
    let path = free_path(dir, &file_stem(&a));
    book.save(&path)?;
    Ok(done(path, lines.len()))
}

/// `방과후_수강현황_비교_2026년9월~12월`
fn file_stem(a: &Analysis) -> String {
    // 이름은 아무 글자나 될 수 있다. 너무 길면 Windows 가 저장하지 못한다.
    let safe = |s: &str| write::sanitize(s).chars().take(40).collect::<String>();
    let last = safe(&a.periods[a.periods.len() - 1].name);
    if a.periods.len() == 1 {
        return format!("방과후_수강현황_{last}");
    }
    let first = safe(&a.periods[0].name);
    // 연도까지 같으면 뒤쪽의 연도를 줄인다 (`2026년9월~12월`)
    let year: String = first.chars().take(5).collect();
    let same_year = year.ends_with('년') && year.chars().take(4).all(|c| c.is_ascii_digit());
    let tail = match last.strip_prefix(&year) {
        Some(t) if same_year && !t.is_empty() => t.to_string(),
        _ => last,
    };
    format!("방과후_수강현황_비교_{first}~{tail}")
}

/// 사람이 저장 자리로 이 폴더를 골라 두었을 수도 있으므로 이미 있는 파일은 피한다.
fn free_path(dir: &Path, stem: &str) -> PathBuf {
    (1..)
        .map(|n| match n {
            1 => dir.join(format!("{stem}.xlsx")),
            n => dir.join(format!("{stem} ({n}).xlsx")),
        })
        .find(|p| !p.exists())
        .expect("끝없이 센다")
}

/// 앱의 표 서식에 증감 색을 더한 것. 색은 화면(`tokens.css`)과 같다.
struct Look {
    s: Styles,
    title: Format,
    note: Format,
    up: Format,
    down: Format,
    same: Format,
    up_rate: Format,
    down_rate: Format,
    same_rate: Format,
}

impl Look {
    fn new() -> Self {
        let s = write::styles();
        let (up, down, same) = (
            Color::RGB(0x000E_7C6B),
            Color::RGB(0x00B3_261E),
            Color::RGB(0x006B_7484),
        );
        let num = |c| s.money.clone().set_num_format("+#,##0;-#,##0;0").set_font_color(c);
        let rate = |c| s.money.clone().set_num_format("+0.0%;-0.0%;0%").set_font_color(c);
        Self {
            title: Format::new().set_bold().set_font_size(13),
            note: Format::new().set_font_color(same),
            up: num(up).set_bold(),
            down: num(down).set_bold(),
            same: num(same),
            up_rate: rate(up),
            down_rate: rate(down),
            same_rate: rate(same),
            s,
        }
    }
}

/// 제목 · 안내 줄을 쓰고 머리글까지 놓는다. 자료가 시작할 줄을 돌려준다.
fn head(
    sheet: &mut Worksheet,
    s: &Look,
    name: &str,
    notes: &[&str],
    cols: &[(String, f64)],
    fixed: u16,
) -> AppResult<u32> {
    sheet.set_name(name)?;
    sheet.write_string_with_format(0, 0, format!("방과후 수강 현황 — {name}"), &s.title)?;
    for (i, n) in notes.iter().enumerate() {
        sheet.write_string_with_format(1 + i as u32, 0, *n, &s.note)?;
    }
    let r = 2 + notes.len() as u32;
    for (c, (h, w)) in cols.iter().enumerate() {
        sheet.write_string_with_format(r, c as u16, h, &s.s.header)?;
        sheet.set_column_width(c as u16, *w)?;
    }
    sheet.set_row_height(r, 22)?;
    sheet.set_freeze_panes(r + 1, fixed)?;
    Ok(r + 1)
}

/// 머리글 줄부터 마지막 자료 줄까지 필터를 건다.
fn filter_on(sheet: &mut Worksheet, first: u32, next: u32, cols: usize) -> AppResult<()> {
    if next > first {
        sheet.autofilter(first - 1, 0, next - 1, cols as u16 - 1)?;
    }
    Ok(())
}

fn col(h: &str, w: f64) -> (String, f64) {
    (h.to_string(), w)
}

/// 이름이 길면 그만큼 넓힌다. 한글은 두 칸을 차지한다.
fn period_cols(a: &Analysis) -> impl Iterator<Item = (String, f64)> + '_ {
    a.periods.iter().map(|p| {
        let w = p.label.chars().map(|c| if c.is_ascii() { 1.0 } else { 2.0 }).sum::<f64>();
        (p.label.clone(), (w + 4.0).clamp(12.0, 40.0))
    })
}

/// 비어 있으면(미운영 · 비교 안 함) `—`, 0명은 숫자 0.
fn count(sheet: &mut Worksheet, s: &Look, r: u32, c: u16, n: Option<i64>) -> AppResult<()> {
    match n {
        Some(n) => sheet.write_number_with_format(r, c, n as f64, &s.s.money)?,
        None => sheet.write_string_with_format(r, c, NONE, &s.s.text)?,
    };
    Ok(())
}

fn delta(sheet: &mut Worksheet, s: &Look, r: u32, c: u16, n: Option<i64>) -> AppResult<()> {
    match n {
        Some(n) => {
            let f = if n > 0 { &s.up } else if n < 0 { &s.down } else { &s.same };
            sheet.write_number_with_format(r, c, n as f64, f)?
        }
        None => sheet.write_string_with_format(r, c, NONE, &s.s.text)?,
    };
    Ok(())
}

fn totals_sheet(sheet: &mut Worksheet, s: &Look, a: &Analysis, base: &str) -> AppResult<()> {
    let many = a.periods.len() > 1;
    let mut cols = vec![col("구분", 18.0)];
    cols.extend(period_cols(a));
    if many {
        cols.extend([col("증감", 10.0), col("증감률", 10.0)]);
    }
    let notes = [
        base,
        "작업공간 전체의 집계입니다. 실수강 학생 수는 여러 부서를 들어도 1명, 수강 건수는 부서마다 1건으로 셉니다.",
    ];
    let first = head(sheet, s, "전체 현황", &notes, &cols, 1)?;

    let mut r = first;
    for (label, pick) in [
        ("실수강 학생 수", (|t| t.students) as fn(&dashboard::DashTotals) -> i64),
        ("수강 건수", |t| t.enrollments),
        ("운영 부서", |t| t.departments),
    ] {
        let v: Vec<i64> = a.totals.iter().map(pick).collect();
        sheet.write_string_with_format(r, 0, label, &s.s.text)?;
        for (i, n) in v.iter().enumerate() {
            count(sheet, s, r, 1 + i as u16, Some(*n))?;
        }
        if many {
            let (old, d) = (v[0], v[v.len() - 1] - v[0]);
            let c = 1 + v.len() as u16;
            delta(sheet, s, r, c, Some(d))?;
            if old == 0 {
                sheet.write_string_with_format(r, c + 1, NONE, &s.s.text)?;
            } else {
                let f = if d > 0 { &s.up_rate } else if d < 0 { &s.down_rate } else { &s.same_rate };
                sheet.write_number_with_format(r, c + 1, d as f64 / old as f64, f)?;
            }
        }
        r += 1;
    }
    filter_on(sheet, first, r, cols.len())
}

fn depts_sheet(
    sheet: &mut Worksheet,
    s: &Look,
    a: &Analysis,
    lines: &[&DashLine],
    notes: &[&str],
) -> AppResult<()> {
    let many = a.periods.len() > 1;
    let mut cols = vec![col("부서·반", 22.0)];
    if many {
        cols.push(col("상태", 13.0));
    }
    cols.extend(period_cols(a));
    if many {
        cols.extend([col("증감", 10.0), col("신규", 10.0), col("종료", 10.0)]);
    }
    let mut notes = notes.to_vec();
    notes.push("‘—’는 그때 운영하지 않은 부서이고, 0은 운영했지만 수강생이 없는 부서입니다.");
    if lines.iter().any(|l| l.row.status == DashDeptStatus::Check) {
        notes.push("‘확인 필요’는 같은 부서인지 알 수 없어 비교하지 않은 부서입니다. 이때 ‘—’는 그 기간의 짝을 정하지 못했다는 뜻입니다.");
    }
    let first = head(sheet, s, "부서별 현황", &notes, &cols, 1)?;

    for (i, l) in lines.iter().enumerate() {
        let r = first + i as u32;
        sheet.write_string_with_format(r, 0, &l.row.label, &s.s.text)?;
        let mut c = 1;
        if many {
            sheet.write_string_with_format(r, c, l.row.status.label(), &s.s.text)?;
            c += 1;
        }
        for n in &l.row.counts {
            count(sheet, s, r, c, *n)?;
            c += 1;
        }
        if many {
            delta(sheet, s, r, c, l.row.delta)?;
            count(sheet, s, r, c + 1, l.row.new_count)?;
            count(sheet, s, r, c + 2, l.row.ended_count)?;
        }
    }
    filter_on(sheet, first, first + lines.len() as u32, cols.len())
}

fn student_cols() -> Vec<(String, f64)> {
    vec![
        col("부서·반", 22.0),
        col("학년", 8.0),
        col("반", 8.0),
        col("번호", 8.0),
        col("학생명", 12.0),
    ]
}

fn student(sheet: &mut Worksheet, s: &Look, r: u32, dept: &str, x: &DashStudent) -> AppResult<()> {
    sheet.write_string_with_format(r, 0, dept, &s.s.text)?;
    sheet.write_number_with_format(r, 1, x.grade as f64, &s.s.text)?;
    sheet.write_string_with_format(r, 2, &x.class_no, &s.s.text)?;
    sheet.write_number_with_format(r, 3, x.student_no as f64, &s.s.text)?;
    sheet.write_string_with_format(r, 4, &x.name, &s.s.text)?;
    Ok(())
}

fn moves_sheet(sheet: &mut Worksheet, s: &Look, lines: &[&DashLine], notes: &[&str]) -> AppResult<()> {
    let mut cols = student_cols();
    cols.push(col("변동 구분", 12.0));
    let mut notes = notes.to_vec();
    notes.push("신규·종료는 위 두 시점만 견준 결과입니다. 사이 기간의 변동은 ‘기간별 수강 이력’에 있습니다.");
    let first = head(sheet, s, "변동 명단", &notes, &cols, 0)?;
    let mut r = first;
    for l in lines {
        for (list, kind) in [(&l.new_students, "신규"), (&l.ended_students, "종료")] {
            for x in list {
                student(sheet, s, r, &l.row.label, x)?;
                sheet.write_string_with_format(r, 5, kind, &s.s.text)?;
                r += 1;
            }
        }
    }
    filter_on(sheet, first, r, cols.len())
}

fn history_sheet(
    sheet: &mut Worksheet,
    s: &Look,
    a: &Analysis,
    lines: &[&DashLine],
    notes: &[&str],
) -> AppResult<()> {
    let many = a.periods.len() > 1;
    let mut cols = student_cols();
    let lead = cols.len() as u16;
    cols.extend(period_cols(a));
    if many {
        cols.push(col("수강 유형", 16.0));
    }
    let mut notes = notes.to_vec();
    notes.push("O는 수강, —는 수강하지 않음입니다. 고른 작업공간만 보고 정한 유형입니다.");
    if lines.iter().any(|l| l.row.status == DashDeptStatus::Check) {
        notes.push("‘확인 필요’ 부서는 같은 부서인지 알 수 없어 그 작업공간의 수강만 적고 나머지는 비워 둡니다.");
    }
    let first = head(sheet, s, "기간별 수강 이력", &notes, &cols, lead)?;

    let mut r = first;
    for l in lines {
        for h in &l.history {
            student(sheet, s, r, &l.row.label, &h.student)?;
            for (i, on) in h.attended.iter().enumerate() {
                let v = if *on { "O" } else { NONE };
                sheet.write_string_with_format(r, lead + i as u16, v, &s.s.text)?;
            }
            sheet.write_string_with_format(
                r,
                lead + a.periods.len() as u16,
                h.pattern.label(),
                &s.s.text,
            )?;
            r += 1;
        }
        // 견주지 않은 부서 — 듣는 것이 확실한 작업공간에만 표시한다
        for x in &l.roster {
            student(sheet, s, r, &l.row.label, x)?;
            for (i, n) in l.row.counts.iter().enumerate() {
                let v = if n.is_some() { "O" } else { "" };
                sheet.write_string_with_format(r, lead + i as u16, v, &s.s.text)?;
            }
            if many {
                let c = lead + a.periods.len() as u16;
                sheet.write_string_with_format(r, c, l.row.status.label(), &s.s.text)?;
            }
            r += 1;
        }
    }
    filter_on(sheet, first, r, cols.len())
}
