//! 지원금 사용 대장 (v0.1.13). 학생은 모두 가명이다.
//!
//! 금액은 실제 정산 엔진(`generate`)이 만든 배분을 쓴다.
//!
//! 방과후 지원금 정책 — 연간 500,000 · 이월 허용, 1학기 · 2학기 각 250,000.
//! 자유수강권 정책  — 연간 300,000, 지원기간 없음.
//! 작업공간 — 4월 · 5월(1학기), 9월(2학기).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use calamine::{open_workbook_auto, Data, Reader};
use rusqlite::params;

use crate::db::Db;
use crate::domain::Program;
use crate::excel;
use crate::model::{
    CostItem, DepartmentInput, EligibilityInput, EnrollmentInput, Fee, Period, StudentInput,
    WorkspaceInput,
};
use crate::repo;
use crate::repo::ledger::{Ledger, LedgerRow};

const 강사료: &str = "INSTRUCTOR";
const 수용비: &str = "OPERATION";
const 재료비: &str = "MATERIAL";

fn fee(code: &str, amount: i64) -> Fee {
    Fee {
        item_code: code.to_string(),
        amount,
    }
}

struct F {
    db: Db,
    year: i64,
    items: Vec<CostItem>,
    ws: HashMap<&'static str, i64>,
    st: HashMap<&'static str, i64>,
    period1: i64,
    period2: i64,
}

impl F {
    /// `b_unlimited` — 나래의 자유수강권을 '무제한' 연간 예외로 둔다.
    fn new(b_unlimited: bool) -> Self {
        let db = Db::open_memory().unwrap();
        let year = db
            .write(|c| repo::year::create_year(c, 2026, "2026학년도"))
            .unwrap();
        let items = db.read(repo::cost_items).unwrap();
        let period = |seq: i64, name: &str, s: &str, e: &str| Period {
            id: None,
            name: name.into(),
            start_date: s.into(),
            end_date: e.into(),
            limit_amount: 250_000,
            seq,
        };
        db.write(|c| {
            repo::policy::save(
                c,
                year,
                Program::Voucher.code(),
                500_000,
                true,
                "",
                &[
                    period(1, "1학기", "2026-03-01", "2026-08-31"),
                    period(2, "2학기", "2026-09-01", "2027-02-28"),
                ],
            )?;
            repo::policy::save(c, year, Program::FreeVoucher.code(), 300_000, false, "", &[])
        })
        .unwrap();
        let (period1, period2) = db
            .read(|c| {
                let id = |seq: i64| -> rusqlite::Result<i64> {
                    c.query_row(
                        "SELECT p.id FROM support_period p JOIN support_policy s ON s.id = p.policy_id
                          WHERE s.year_id = ?1 AND s.program = 'VOUCHER' AND p.seq = ?2",
                        params![year, seq],
                        |r| r.get(0),
                    )
                };
                Ok((id(1)?, id(2)?))
            })
            .unwrap();

        let mut f = Self {
            db,
            year,
            items,
            ws: HashMap::new(),
            st: HashMap::new(),
            period1,
            period2,
        };
        f.workspace("4월", "2026-04-01", "2026-04-30");
        f.workspace("5월", "2026-05-01", "2026-05-31");
        f.workspace("9월", "2026-09-01", "2026-09-30");

        f.student("A", 3, "1", 1, "가온");
        f.student("B", 3, "1", 2, "나래");
        f.student("C", 3, "2", 1, "다솜");
        f.student("D", 4, "1", 1, "라온");
        f.eligible("A", Program::Voucher);
        f.eligible("B", Program::FreeVoucher);
        f.eligible("C", Program::Voucher); // 쓴 것이 없어도 대장에 나온다
        if b_unlimited {
            let (year, b) = (f.year, f.st["B"]);
            // 엔진이 무제한을 몰라도 같은 결과가 나오도록 금액도 넉넉히 둔다.
            f.db.write(|c| {
                c.execute(
                    "INSERT INTO support_grant (year_id, student_id, program, period_id, amount, unlimited)
                     VALUES (?1, ?2, 'FREE_VOUCHER', NULL, 10000000, 1)",
                    params![year, b],
                )?;
                Ok(())
            })
            .unwrap();
        }

        // 가온 — 방과후 지원금
        f.enroll("4월", "로봇과학", "A", vec![fee(강사료, 60_000), fee(수용비, 5_000)], "A");
        f.enroll("5월", "바둑", "A", vec![fee(강사료, 70_000)], "A");
        f.enroll("9월", "로봇과학", "A", vec![fee(강사료, 100_000), fee(재료비, 20_000)], "A");
        // 나래 — 자유수강권 80,000 / 70,000 / 90,000
        f.enroll("4월", "창의미술", "B", vec![fee(강사료, 80_000)], "B");
        f.enroll("5월", "창의미술", "B", vec![fee(강사료, 70_000)], "B");
        f.enroll("9월", "창의미술", "B", vec![fee(강사료, 90_000)], "B");
        // 라온 — 지원 대상이 아니다 (수익자만)
        f.enroll("4월", "바둑", "A", vec![fee(강사료, 30_000)], "D");

        for w in ["4월", "5월", "9월"] {
            let ws = f.ws[w];
            f.db.write(|c| repo::settle::generate(c, ws)).unwrap();
        }
        f
    }

    fn workspace(&mut self, key: &'static str, s: &str, e: &str) {
        let year = self.year;
        let id = self
            .db
            .write(|c| {
                repo::year::create_workspace(
                    c,
                    year,
                    &WorkspaceInput {
                        name: key.into(),
                        start_date: s.into(),
                        end_date: e.into(),
                        note: None,
                    },
                )
            })
            .unwrap();
        self.ws.insert(key, id);
    }

    fn student(&mut self, key: &'static str, grade: i64, class_no: &str, no: i64, name: &str) {
        let year = self.year;
        let id = self
            .db
            .write(|c| {
                repo::student::create(
                    c,
                    year,
                    &StudentInput {
                        grade,
                        class_no: class_no.into(),
                        student_no: no,
                        name: name.into(),
                        note: None,
                    },
                )
            })
            .unwrap();
        self.st.insert(key, id);
    }

    fn eligible(&self, student: &str, program: Program) {
        let s = self.st[student];
        self.db
            .write(|c| {
                repo::eligibility::create(
                    c,
                    self.year,
                    &EligibilityInput {
                        student_id: s,
                        program: program.code().into(),
                        valid_from: None,
                        valid_to: None,
                        note: None,
                    },
                )
            })
            .unwrap();
    }

    /// 그 작업공간에 부서가 없으면 만들고, 학생을 넣는다.
    fn enroll(&self, ws: &str, name: &str, class_name: &str, fees: Vec<Fee>, student: &str) {
        let ws = self.ws[ws];
        let s = self.st[student];
        self.db
            .write(|c| {
                let found: Option<i64> = c
                    .query_row(
                        "SELECT id FROM department WHERE workspace_id = ?1 AND name = ?2 AND class_name = ?3",
                        params![ws, name, class_name],
                        |r| r.get(0),
                    )
                    .ok();
                let d = match found {
                    Some(d) => d,
                    None => repo::department::create(
                        c,
                        ws,
                        &DepartmentInput {
                            name: name.into(),
                            class_name: Some(class_name.into()),
                            teacher: None,
                            days: None,
                            note: None,
                            fees,
                            capacity: None,
                            allowed_grades: Vec::new(),
                            custom_sessions: 0,
                        },
                    )?,
                };
                repo::enrollment::create(
                    c,
                    ws,
                    &EnrollmentInput {
                        student_id: s,
                        department_id: d,
                        fees: Vec::new(),
                        reason: None,
                    },
                    &self.items,
                )
            })
            .unwrap();
    }

    fn ledger(&self, program: Program, period: Option<i64>) -> Ledger {
        self.db
            .read(|c| repo::ledger::ledger(c, self.year, program, period))
            .unwrap()
    }

    fn row<'a>(&self, l: &'a Ledger, student: &str) -> Option<&'a LedgerRow> {
        let id = self.st[student];
        l.rows.iter().find(|r| r.student_id == id)
    }
}

fn names(l: &Ledger) -> Vec<&str> {
    l.columns.iter().map(|c| c.name.as_str()).collect()
}

#[test]
fn 방과후_지원금_작업공간별로_누적된다() {
    let f = F::new(false);
    let l = f.ledger(Program::Voucher, None);
    assert_eq!(names(&l), ["4월", "5월", "9월"]);
    assert!(l.stale.is_empty(), "{:?}", l.stale);

    let a = f.row(&l, "A").unwrap();
    assert_eq!(a.usage, [65_000, 70_000, 120_000]);
    assert_eq!(a.total, 255_000);
    assert_eq!(a.limit, Some(500_000));
    assert_eq!(a.remaining, Some(245_000));
    assert!(!a.unlimited);

    // 쓴 것이 없는 지원대상자도 나오고, 대상이 아닌 학생은 나오지 않는다
    let c = f.row(&l, "C").unwrap();
    assert_eq!((c.total, c.remaining), (0, Some(500_000)));
    assert!(f.row(&l, "D").is_none());
    assert!(f.row(&l, "B").is_none(), "자유수강권만 쓴 학생은 방과후 지원금 대장에 없다");

    // 1학기 — 4월 · 5월만, 한도는 1학기 한도
    let l1 = f.ledger(Program::Voucher, Some(f.period1));
    assert_eq!(names(&l1), ["4월", "5월"]);
    let a1 = f.row(&l1, "A").unwrap();
    assert_eq!((a1.total, a1.limit, a1.remaining), (135_000, Some(250_000), Some(115_000)));

    // 2학기 — 이월 허용: 250,000 + (250,000 − 135,000) = 365,000
    let l2 = f.ledger(Program::Voucher, Some(f.period2));
    assert_eq!(names(&l2), ["9월"]);
    assert_eq!(l2.period_name, "2학기");
    let a2 = f.row(&l2, "A").unwrap();
    assert_eq!((a2.total, a2.limit, a2.remaining), (120_000, Some(365_000), Some(245_000)));
}

#[test]
fn 자유수강권_작업공간별로_누적된다() {
    let f = F::new(false);
    let l = f.ledger(Program::FreeVoucher, None);
    let b = f.row(&l, "B").unwrap();
    assert_eq!(b.usage, [80_000, 70_000, 90_000]);
    assert_eq!(b.total, 240_000);
    assert_eq!((b.limit, b.remaining), (Some(300_000), Some(60_000)));
    assert!(f.row(&l, "A").is_none());
}

#[test]
fn 학생_상세는_부서_항목별_줄과_흐름을_준다() {
    let f = F::new(false);
    let d = f
        .db
        .read(|c| repo::ledger::student(c, f.year, Program::Voucher, None, f.st["A"]))
        .unwrap();
    let lines: Vec<(&str, &str, &str, i64)> = d
        .lines
        .iter()
        .map(|x| (x.workspace_name.as_str(), x.dept_label.as_str(), x.item_name.as_str(), x.amount))
        .collect();
    assert_eq!(
        lines,
        [
            ("4월", "로봇과학A", "강사료", 60_000),
            ("4월", "로봇과학A", "수용비", 5_000),
            ("5월", "바둑A", "강사료", 70_000),
            ("9월", "로봇과학A", "강사료", 100_000),
            ("9월", "로봇과학A", "재료비", 20_000),
        ]
    );
    let flow: Vec<(i64, i64, i64, Option<i64>)> = d
        .flows
        .iter()
        .map(|x| (x.before, x.used, x.cumulative, x.remaining))
        .collect();
    assert_eq!(
        flow,
        [
            (0, 65_000, 65_000, Some(435_000)),
            (65_000, 70_000, 135_000, Some(365_000)),
            (135_000, 120_000, 255_000, Some(245_000)),
        ]
    );
}

#[test]
fn 무제한_자유수강권은_한도와_잔액이_없다() {
    let f = F::new(true);
    let l = f.ledger(Program::FreeVoucher, None);
    let b = f.row(&l, "B").unwrap();
    assert_eq!(b.usage, [80_000, 70_000, 90_000]);
    assert_eq!(b.total, 240_000);
    assert!(b.unlimited);
    assert_eq!((b.limit, b.remaining), (None, None));

    let d = f
        .db
        .read(|c| repo::ledger::student(c, f.year, Program::FreeVoucher, None, f.st["B"]))
        .unwrap();
    assert!(d.flows.iter().all(|x| x.remaining.is_none()));
    assert_eq!(d.flows.last().unwrap().cumulative, 240_000);
}

#[test]
fn 정산이_최신이_아닌_작업공간을_알린다() {
    let mut f = F::new(false);
    // 5월 자료를 고쳐 정산을 낡게 만들고, 정산하지 않은 10월을 더한다
    f.enroll("5월", "창의미술", "B", vec![], "C");
    f.workspace("10월", "2026-10-01", "2026-10-31");
    let l = f.ledger(Program::Voucher, None);
    assert!(l.stale.contains(&"5월".to_string()), "{:?}", l.stale);
    assert!(l.stale.contains(&"10월".to_string()), "{:?}", l.stale);
    assert!(!l.stale.contains(&"4월".to_string()));
    let state = |n: &str| l.columns.iter().find(|c| c.name == n).unwrap().state.clone();
    assert_eq!(state("4월"), "FRESH");
    assert_eq!(state("10월"), "NONE");
    // 숫자는 마지막 정산 기준 그대로
    assert_eq!(f.row(&l, "A").unwrap().usage, [65_000, 70_000, 120_000, 0]);
}

// ─────────────────────────────────────────────── Excel

fn tmp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("afterschool-ledger-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn read_cells(path: &Path) -> Vec<Vec<Data>> {
    let mut wb = open_workbook_auto(path).unwrap();
    let names = wb.sheet_names().to_vec();
    let range = wb.worksheet_range(&names[0]).unwrap();
    range.rows().map(|r| r.to_vec()).collect()
}

fn s(d: &Data) -> String {
    excel::read::text(d)
}

fn n(d: &Data) -> i64 {
    match d {
        Data::Float(v) => *v as i64,
        Data::Int(v) => *v,
        other => panic!("금액이 숫자 셀이 아니다: {other:?}"),
    }
}

#[test]
fn 엑셀_사용현황과_상세내역이_화면과_같다() {
    let f = F::new(true);
    let dir = tmp_dir("free");
    let l = f.ledger(Program::FreeVoucher, None);

    let r = f
        .db
        .read(|c| excel::ledger::export_summary(c, f.year, Program::FreeVoucher, None, &dir))
        .unwrap();
    assert!(r.name.starts_with("지원금사용대장_자유수강권_2026학년도_학년도전체_"), "{}", r.name);
    let cells = read_cells(Path::new(&r.path));
    let head: Vec<String> = cells[0].iter().map(s).collect();
    assert_eq!(
        head,
        ["학년", "반", "번호", "이름", "4월", "5월", "9월", "누적 사용", "지원 한도", "잔액"]
    );
    assert_eq!(cells.len() - 1, l.rows.len());
    let b = f.row(&l, "B").unwrap();
    let line = cells.iter().find(|c| s(&c[3]) == "나래").unwrap();
    let used: Vec<i64> = line[4..7].iter().map(n).collect();
    assert_eq!(used, b.usage);
    assert_eq!(n(&line[7]), b.total);
    assert_eq!((s(&line[8]).as_str(), s(&line[9]).as_str()), ("무제한", "-"));

    let r = f
        .db
        .read(|c| excel::ledger::export_detail(c, f.year, Program::FreeVoucher, None, None, &dir))
        .unwrap();
    let cells = read_cells(Path::new(&r.path));
    let head: Vec<String> = cells[0].iter().map(s).collect();
    assert_eq!(head, ["학년", "반", "번호", "이름", "작업공간", "부서", "항목", "사용금액"]);
    let lines = f
        .db
        .read(|c| repo::ledger::lines(c, f.year, Program::FreeVoucher, None, None))
        .unwrap();
    assert_eq!(cells.len() - 1, lines.len());
    for (row, x) in cells[1..].iter().zip(&lines) {
        assert_eq!(s(&row[3]), x.name);
        assert_eq!(s(&row[4]), x.workspace_name);
        assert_eq!(s(&row[5]), x.dept_label);
        assert_eq!(s(&row[6]), x.item_name);
        assert_eq!(n(&row[7]), x.amount);
    }
    let sum: i64 = cells[1..].iter().filter(|c| s(&c[3]) == "나래").map(|c| n(&c[7])).sum();
    assert_eq!(sum, b.total);
}
