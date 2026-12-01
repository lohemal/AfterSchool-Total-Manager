//! 지원금 사용 대장 Excel (v0.1.13).
//!
//! **이 파일은 계산하지 않는다.** `repo::ledger` 가 만든 대장 · 상세 줄을 그대로
//! 쓴다 — 화면과 숫자가 같다. 합계 행은 넣지 않는다.

use std::path::Path;

use rusqlite::Connection;
use rust_xlsxwriter::Workbook;

use crate::domain::Program;
use crate::error::AppResult;
use crate::excel::write::{self, DEFAULT_WIDTH};
use crate::excel::{done, ExportResult};
use crate::repo;
use crate::repo::ledger::{Ledger, LedgerLine};

const W_NAME: f64 = 11.0;
const W_TEXT: f64 = 18.0;
const W_MONEY: f64 = 12.0;

/// 파일 이름 앞부분 — `지원금사용대장_방과후지원금` 처럼.
fn base(l: &Ledger, what: &str) -> String {
    format!("{}_{}", what, l.program_label.replace(' ', ""))
}

/// 학생별 사용 현황.
pub fn export_summary(
    conn: &Connection,
    year_id: i64,
    program: Program,
    period_id: Option<i64>,
    dir: &Path,
) -> AppResult<ExportResult> {
    let l = repo::ledger::ledger(conn, year_id, program, period_id)?;
    let year = repo::year::get_year(conn, year_id)?;
    write_summary(&l, &[year.name.as_str(), l.period_name.as_str()], dir)
}

/// 상세 사용내역. `student_id`를 주면 그 학생만.
pub fn export_detail(
    conn: &Connection,
    year_id: i64,
    program: Program,
    period_id: Option<i64>,
    student_id: Option<i64>,
    dir: &Path,
) -> AppResult<ExportResult> {
    let l = repo::ledger::ledger(conn, year_id, program, period_id)?;
    let lines = repo::ledger::lines(conn, year_id, program, period_id, student_id)?;
    let year = repo::year::get_year(conn, year_id)?;
    let who = match student_id.and_then(|s| l.rows.iter().find(|r| r.student_id == s)) {
        Some(r) => format!("{}학년 {}반 {}번 {}", r.grade, r.class_no, r.student_no, r.name),
        None => String::new(),
    };
    write_detail(
        &l,
        &lines,
        &[year.name.as_str(), l.period_name.as_str(), who.as_str()],
        dir,
    )
}

pub fn write_summary(l: &Ledger, scope: &[&str], dir: &Path) -> AppResult<ExportResult> {
    let path = write::export_path(dir, &base(l, "지원금사용대장"), scope)?;
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    let s = write::styles();
    sheet.set_name("학생별 사용 현황")?;

    let mut head: Vec<String> = ["학년", "반", "번호", "이름"].map(String::from).to_vec();
    head.extend(l.columns.iter().map(|c| c.name.clone()));
    head.extend(["누적 사용", "지원 한도", "잔액"].map(String::from));
    for (c, h) in head.iter().enumerate() {
        sheet.write_string_with_format(0, c as u16, h, &s.header)?;
        let w = match c {
            0..=2 => DEFAULT_WIDTH * 0.7,
            3 => W_NAME,
            _ => W_MONEY,
        };
        sheet.set_column_width(c as u16, w)?;
    }
    sheet.set_row_height(0, 22)?;

    for (i, row) in l.rows.iter().enumerate() {
        let r = 1 + i as u32;
        sheet.write_string_with_format(r, 0, row.grade.to_string(), &s.text)?;
        sheet.write_string_with_format(r, 1, &row.class_no, &s.text)?;
        sheet.write_string_with_format(r, 2, row.student_no.to_string(), &s.text)?;
        sheet.write_string_with_format(r, 3, &row.name, &s.text)?;
        let mut c: u16 = 4;
        for v in &row.usage {
            sheet.write_number_with_format(r, c, *v as f64, &s.money)?;
            c += 1;
        }
        sheet.write_number_with_format(r, c, row.total as f64, &s.money)?;
        match (row.limit, row.remaining) {
            (Some(lim), Some(rem)) => {
                sheet.write_number_with_format(r, c + 1, lim as f64, &s.money)?;
                sheet.write_number_with_format(r, c + 2, rem as f64, &s.money)?;
            }
            _ => {
                sheet.write_string_with_format(r, c + 1, "무제한", &s.text)?;
                sheet.write_string_with_format(r, c + 2, "-", &s.text)?;
            }
        }
        sheet.set_row_height(r, 18)?;
    }

    let last_col = head.len() as u16 - 1;
    sheet.set_freeze_panes(1, 4)?;
    if !l.rows.is_empty() {
        sheet.autofilter(0, 0, l.rows.len() as u32, last_col)?;
    }
    book.save(&path)?;
    Ok(done(path, l.rows.len()))
}

pub fn write_detail(
    l: &Ledger,
    lines: &[LedgerLine],
    scope: &[&str],
    dir: &Path,
) -> AppResult<ExportResult> {
    let path = write::export_path(dir, &base(l, "지원금사용내역"), scope)?;
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    let s = write::styles();
    sheet.set_name("상세 사용내역")?;

    let head = ["학년", "반", "번호", "이름", "작업공간", "부서", "항목", "사용금액"];
    for (c, h) in head.iter().enumerate() {
        sheet.write_string_with_format(0, c as u16, *h, &s.header)?;
        let w = match c {
            0..=2 => DEFAULT_WIDTH * 0.7,
            3 => W_NAME,
            4 | 5 => W_TEXT,
            6 => DEFAULT_WIDTH,
            _ => W_MONEY,
        };
        sheet.set_column_width(c as u16, w)?;
    }
    sheet.set_row_height(0, 22)?;

    for (i, x) in lines.iter().enumerate() {
        let r = 1 + i as u32;
        sheet.write_string_with_format(r, 0, x.grade.to_string(), &s.text)?;
        sheet.write_string_with_format(r, 1, &x.class_no, &s.text)?;
        sheet.write_string_with_format(r, 2, x.student_no.to_string(), &s.text)?;
        sheet.write_string_with_format(r, 3, &x.name, &s.text)?;
        sheet.write_string_with_format(r, 4, &x.workspace_name, &s.text)?;
        sheet.write_string_with_format(r, 5, &x.dept_label, &s.text)?;
        sheet.write_string_with_format(r, 6, &x.item_name, &s.text)?;
        sheet.write_number_with_format(r, 7, x.amount as f64, &s.money)?;
        sheet.set_row_height(r, 18)?;
    }

    sheet.set_freeze_panes(1, 4)?;
    if !lines.is_empty() {
        sheet.autofilter(0, 0, lines.len() as u32, head.len() as u16 - 1)?;
    }
    book.save(&path)?;
    Ok(done(path, lines.len()))
}
