//! 대시보드 Excel 시험. 만든 파일을 다시 읽어 화면 집계와 맞춘다. 학생은 모두 가명이다.

use std::path::{Path, PathBuf};

use rusqlite::params;

use super::cells::{read_sheet, sheet_names, Cell};
use super::dashboard::{export, DashFilter};
use crate::db::Db;
use crate::model::{StudentInput, WorkspaceInput};
use crate::repo;
use crate::repo::dashboard as dash;

struct F {
    db: Db,
    dir: PathBuf,
    ws: Vec<i64>,
}

impl Drop for F {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const PHONE: &str = "010-0000-0001";
const NAMES: [&str; 4] = ["김가명", "이가명", "박가명", "최가명"];

/// 로봇과학A: 김(1111) 이(0111) 박(1100) 최(0100) · 바둑: 9월만 김
fn fixture(tag: &str, names: &[&str]) -> F {
    let dir = std::env::temp_dir().join(format!("afterschool-dash-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    let db = Db::open_memory().unwrap();
    let ws = db
        .write(|c| {
            let y = repo::year::create_year(c, 2026, "2026학년도")?;
            let mut students = vec![];
            for (i, n) in NAMES.iter().enumerate() {
                let input = StudentInput {
                    grade: 3,
                    class_no: "2".into(),
                    student_no: i as i64 + 1,
                    name: (*n).into(),
                    note: None,
                };
                students.push(repo::student::create(c, y, &input)?);
            }
            c.execute("UPDATE student SET phone = ?1, phone2 = ?1", [PHONE])?;
            let plan: [&[usize]; 4] = [&[0, 2], &[0, 1, 2, 3], &[0, 1], &[0, 1]];
            let mut out = vec![];
            for (i, name) in names.iter().enumerate() {
                let m = 9 + i;
                let w = repo::year::create_workspace(
                    c,
                    y,
                    &WorkspaceInput {
                        name: (*name).into(),
                        start_date: format!("2026-{m:02}-01"),
                        end_date: format!("2026-{m:02}-28"),
                        note: None,
                    },
                )?;
                out.push(w);
                let mut dept = |name: &str, class: &str, who: &[usize]| -> crate::error::AppResult<()> {
                    c.execute(
                        "INSERT INTO department (workspace_id, name, class_name) VALUES (?1, ?2, ?3)",
                        params![w, name, class],
                    )?;
                    let d = c.last_insert_rowid();
                    for s in who {
                        c.execute(
                            "INSERT INTO enrollment (workspace_id, student_id, department_id) VALUES (?1, ?2, ?3)",
                            params![w, students[*s], d],
                        )?;
                    }
                    Ok(())
                };
                dept("로봇과학", "A", plan[i])?;
                if i == 0 {
                    dept("바둑", "", &[0])?;
                }
            }
            Ok(out)
        })
        .unwrap();
    F { db, dir, ws }
}

const MONTHS: [&str; 4] = ["2026년 9월", "2026년 10월", "2026년 11월", "2026년 12월"];

impl F {
    fn export(&self, students: bool, filter: Option<&DashFilter>) -> PathBuf {
        let (cur, before) = self.ws.split_last().unwrap();
        let r = self
            .db
            .read(|c| export(c, *cur, before, students, filter, &self.dir))
            .unwrap();
        PathBuf::from(r.path)
    }
}

/// 머리글 줄부터의 표를 글자로. 숫자 셀은 `#` 를 붙여 글자와 가른다.
fn table(path: &Path, sheet: &str, head: &str) -> Vec<Vec<String>> {
    let rows = read_sheet(&std::fs::read(path).unwrap(), sheet).unwrap().rows;
    let text = |c: &Cell| match c {
        Cell::Text(s) => s.clone(),
        Cell::Number(n) => format!("#{n}"),
        _ => String::new(),
    };
    rows.iter()
        .map(|r| r.iter().map(text).collect::<Vec<_>>())
        .skip_while(|r| r[0] != head)
        .collect()
}

/// xlsx 안 모든 파일의 내용.
fn raw(path: &Path) -> String {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut out = String::new();
    for i in 0..zip.len() {
        let mut b = vec![];
        zip.by_index(i).unwrap().read_to_end(&mut b).unwrap();
        out.push_str(&String::from_utf8_lossy(&b));
    }
    out
}

#[test]
fn 통계만_내면_학생_이름이_파일_어디에도_없고_값은_화면과_같다() {
    let f = fixture("stat", &MONTHS);
    let path = f.export(false, None);
    assert_eq!(path.file_name().unwrap().to_str().unwrap(), "방과후_수강현황_비교_2026년9월~12월.xlsx");
    assert_eq!(sheet_names(&std::fs::read(&path).unwrap()).unwrap(), ["전체 현황", "부서별 현황"]);
    let all = raw(&path);
    assert!(all.contains("로봇과학A") && all.contains("autoFilter") && all.contains("frozen"));
    assert!(NAMES.iter().all(|n| !all.contains(n)) && !all.contains(PHONE));

    let v = f.db.read(|c| dash::compare(c, f.ws[3], Some(&f.ws[..3]))).unwrap();
    let t = table(&path, "전체 현황", "구분");
    assert_eq!(t[0], ["구분", MONTHS[0], MONTHS[1], MONTHS[2], MONTHS[3], "증감", "증감률"]);
    assert_eq!(t[2], ["수강 건수", "#3", "#4", "#2", "#2", "#-1", "#-0.3333333333333333"]);
    for (i, w) in v.totals.iter().enumerate() {
        assert_eq!(t[1][1 + i], format!("#{}", w.students));
        assert_eq!(t[2][1 + i], format!("#{}", w.enrollments));
        assert_eq!(t[3][1 + i], format!("#{}", w.departments));
    }

    let t = table(&path, "부서별 현황", "부서·반");
    let cell = |n: Option<i64>| n.map_or("—".to_string(), |n| format!("#{n}"));
    for (row, r) in t[1..].iter().zip(&v.rows) {
        let mut want = vec![r.label.clone(), r.status.label().to_string()];
        want.extend(r.counts.iter().map(|n| cell(*n)));
        want.extend([r.delta, r.new_count, r.ended_count].map(cell));
        assert_eq!(row, &want);
    }
    assert_eq!(t.len(), 1 + v.rows.len());
    assert_eq!(t[2], ["바둑", "현재 미운영", "#1", "—", "—", "—", "#-1", "#0", "#1"]);
}

#[test]
fn 학생_상세에는_변동_명단과_이력이_있고_연락처는_없다() {
    let f = fixture("detail", &MONTHS);
    let path = f.export(true, None);
    assert!(!raw(&path).contains(PHONE));

    let t = table(&path, "변동 명단", "부서·반");
    let got: Vec<_> = t[1..].iter().map(|r| (r[0].as_str(), r[4].as_str(), r[5].as_str())).collect();
    assert_eq!(
        got,
        vec![("로봇과학A", "이가명", "신규"), ("로봇과학A", "박가명", "종료"), ("바둑", "김가명", "종료")]
    );
    assert_eq!(t[1][..4], ["로봇과학A", "#3", "2", "#2"]);

    let t = table(&path, "기간별 수강 이력", "부서·반");
    let got: Vec<_> = t[1..].iter().map(|r| format!("{} {} {}", r[4], r[5..9].concat(), r[9])).collect();
    assert_eq!(
        got,
        vec![
            "김가명 OOOO 전체 기간 계속",
            "이가명 —OOO 신규 수강",
            "박가명 OO—— 수강 종료",
            "최가명 —O—— 중간 기간에만",
            "김가명 O——— 수강 종료",
        ]
    );
}

#[test]
fn 필터_결과만_내면_그_줄만_있고_조건을_적는다() {
    let f = fixture("filter", &MONTHS);
    let v = f.db.read(|c| dash::compare(c, f.ws[3], Some(&f.ws[..3]))).unwrap();
    let pick = DashFilter { keys: vec![v.rows[1].key], condition: "부서명 검색 ‘바둑’".into() };
    let path = f.export(true, Some(&pick));
    let t = table(&path, "부서별 현황", "부서·반");
    assert_eq!((t.len(), t[1][0].as_str()), (2, "바둑"));
    let all = raw(&path);
    assert!(all.contains("현재 검색·필터 결과 1개 (전체 2개 중) · 조건: 부서명 검색 ‘바둑’"));
    // 보이지 않는 부서의 학생은 넣지 않는다
    assert!(!all.contains("이가명") && !all.contains("로봇과학A"));

    // 같은 이름이 있으면 덮어쓰지 않는다
    let again = f.export(false, None);
    assert!(again.to_str().unwrap().ends_with("12월 (2).xlsx") && path.exists());

    let gone = DashFilter { keys: vec![-1], condition: String::new() };
    let r = f.db.read(|c| export(c, f.ws[3], &[], false, Some(&gone), &f.dir));
    assert_eq!(r.unwrap_err().code, "NOT_FOUND");
}

#[test]
fn 비교_없이도_만들고_이름의_못쓰는_글자를_지운다() {
    let f = fixture("one", &["1/2기: 여름", "2기"]);
    let path = f.export(false, None);
    assert_eq!(path.file_name().unwrap().to_str().unwrap(), "방과후_수강현황_비교_12기여름~2기.xlsx");
    let r = f.db.read(|c| export(c, f.ws[0], &[], true, None, &f.dir)).unwrap();
    assert_eq!(r.name, "방과후_수강현황_12기여름.xlsx");
    let t = table(Path::new(&r.path), "부서별 현황", "부서·반");
    assert_eq!(t[0], ["부서·반", "1/2기: 여름"]);
    let t = table(Path::new(&r.path), "기간별 수강 이력", "부서·반");
    assert_eq!(t.len(), 4);
}
