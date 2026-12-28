//! 014 승격 시험 — 연락처 칸과 안내 표를 더해도 기존 자료 · 자료판 · 정산이 그대로인가.
//! 과거 수강에서 '미안내' 줄이 생기지 않는가. 학생은 모두 가명이다.

use rusqlite::Connection;

use crate::db::{migrate, Db};
use crate::model::{DepartmentInput, EnrollmentInput, Fee, StudentInput, WorkspaceInput};
use crate::repo;

fn dump(c: &Connection) -> Vec<String> {
    let tables: Vec<String> = c
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
                AND name <> 'enroll_notice' ORDER BY name",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let mut out = Vec::new();
    for t in tables {
        let cols: Vec<String> = c
            .prepare(&format!(
                "SELECT '\"' || name || '\"' FROM pragma_table_info('{t}') WHERE name NOT IN ('phone', 'phone2')"
            ))
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let mut st = c.prepare(&format!("SELECT {} FROM \"{t}\"", cols.join(","))).unwrap();
        let mut rows = st.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let line: Vec<String> = (0..cols.len()).map(|i| format!("{:?}", r.get_ref(i).unwrap())).collect();
            out.push(format!("{t}|{}", line.join("|")));
        }
    }
    out.sort();
    out
}

#[test]
fn 열면_014_가_한_번만_적용되고_자료판과_정산은_그대로다() {
    let dir = std::env::temp_dir().join("afterschool-mig014");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old.db");
    let ws = {
        let mut c = Connection::open(&path).unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        migrate::run_up_to(&mut c, 13).unwrap();
        let year = repo::year::create_year(&c, 2026, "2026학년도").unwrap();
        let ws = repo::year::create_workspace(
            &c,
            year,
            &WorkspaceInput {
                name: "12월".into(),
                start_date: "2026-12-01".into(),
                end_date: "2026-12-31".into(),
                note: None,
            },
        )
        .unwrap();
        let items = repo::cost_items(&c).unwrap();
        let dept = repo::department::create(
            &c,
            ws,
            &DepartmentInput {
                name: "로봇과학".into(),
                class_name: Some("A".into()),
                teacher: None,
                days: None,
                note: None,
                fees: vec![Fee { item_code: "INSTRUCTOR".into(), amount: 30_000 }],
                capacity: None,
                allowed_grades: Vec::new(),
                custom_sessions: 0,
            },
        )
        .unwrap();
        for no in 1..=3 {
            let s = repo::student::create(
                &c,
                year,
                &StudentInput {
                    grade: 3,
                    class_no: "1".into(),
                    student_no: no,
                    name: format!("가명{no}"),
                    note: None,
                },
            )
            .unwrap();
            repo::enrollment::create(
                &c,
                ws,
                &EnrollmentInput { student_id: s, department_id: dept, fees: Vec::new(), reason: None },
                &items,
            )
            .unwrap();
        }
        repo::settle::generate(&c, ws).unwrap();
        ws
    };
    let before = {
        let c = Connection::open(&path).unwrap();
        dump(&c)
    };

    for _ in 0..2 {
        // 두 번째 열기에서는 아무 일도 없어야 한다
        let db = Db::open(&path).unwrap();
        db.read(|c| {
            assert_eq!(migrate::current_version(c)?, migrate::latest_version());
            assert!(dump(c) == before, "기존 표 · 자료판 · 정산이 바뀌었다");
            assert_eq!(repo::settle::status(c, ws)?.state, "FRESH");
            let n: i64 = c.query_row("SELECT COUNT(*) FROM enroll_notice", [], |r| r.get(0))?;
            assert_eq!(n, 0, "과거 수강이 미안내로 생겼다");
            let n: i64 = c.query_row(
                "SELECT COUNT(*) FROM student WHERE phone <> '' OR phone2 <> ''",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(n, 0);
            let fk: i64 = c.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get(0))?;
            assert_eq!(fk, 0);
            let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
            assert_eq!(ok, "ok");
            Ok(())
        })
        .unwrap();
    }
    let backups = std::fs::read_dir(dir.join("backups"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("before-migrate-v13-"))
        .count();
    assert_eq!(backups, 1);
}
