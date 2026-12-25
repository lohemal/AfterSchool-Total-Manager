//! 대시보드 비교 시험. 학생은 모두 가명이다.

use rusqlite::params;

use super::dashboard::{self, DashCompare, DashDeptDetail, DashDeptRow, DashDeptStatus as S};
use crate::db::Db;
use crate::error::AppResult;
use crate::model::{StudentInput, WorkspaceInput};
use crate::repo;

struct T {
    db: Db,
    year: i64,
}

impl T {
    fn new() -> Self {
        let db = Db::open_memory().unwrap();
        let year = db
            .write(|c| repo::year::create_year(c, 2026, "2026학년도"))
            .unwrap();
        Self { db, year }
    }

    fn ws(&self, name: &str, s: &str, e: &str) -> i64 {
        let input = WorkspaceInput {
            name: name.into(),
            start_date: s.into(),
            end_date: e.into(),
            note: None,
        };
        self.db
            .write(|c| repo::year::create_workspace(c, self.year, &input))
            .unwrap()
    }

    /// 9월 · 10월
    fn two(&self) -> (i64, i64) {
        (
            self.ws("9월", "2026-09-01", "2026-09-30"),
            self.ws("10월", "2026-10-01", "2026-10-31"),
        )
    }

    fn student(&self, class_no: &str, no: i64, name: &str) -> i64 {
        let input = StudentInput {
            grade: 3,
            class_no: class_no.into(),
            student_no: no,
            name: name.into(),
            note: None,
        };
        self.db
            .write(|c| repo::student::create(c, self.year, &input))
            .unwrap()
    }

    fn students(&self, n: i64) -> Vec<i64> {
        (1..=n).map(|i| self.student("1", i, &format!("학생{i}"))).collect()
    }

    /// 빈칸이 섞인 이름도 넣어야 하므로 저장 함수를 거치지 않는다.
    fn dept(&self, ws: i64, name: &str, class: &str) -> i64 {
        self.db
            .write(|c| {
                c.execute(
                    "INSERT INTO department (workspace_id, name, class_name) VALUES (?1, ?2, ?3)",
                    params![ws, name, class],
                )?;
                Ok(c.last_insert_rowid())
            })
            .unwrap()
    }

    fn enroll(&self, ws: i64, dept: i64, students: &[i64]) -> i64 {
        self.db
            .write(|c| {
                for s in students {
                    c.execute(
                        "INSERT INTO enrollment (workspace_id, student_id, department_id)
                         VALUES (?1, ?2, ?3)",
                        params![ws, s, dept],
                    )?;
                }
                Ok(c.last_insert_rowid())
            })
            .unwrap()
    }

    fn try_compare(&self, ws: i64, other: Option<i64>) -> AppResult<DashCompare> {
        self.db.read(|c| dashboard::compare(c, ws, other))
    }

    /// 비교하고, **모든 줄**의 상세 명단이 요약과 같은지 함께 확인한다.
    fn compare(&self, ws: i64, other: Option<i64>) -> DashCompare {
        let v = self.try_compare(ws, other).unwrap();
        for r in &v.rows {
            let d = self.detail(&v, r);
            let n = |x: &[dashboard::DashStudent]| x.len() as i64;
            if r.status == S::Check {
                assert_eq!((r.new_count, r.ended_count, r.kept_count), (None, None, None));
                assert_eq!(n(&d.unmatched_students), r.previous_count + r.current_count);
            } else {
                assert_eq!(Some(n(&d.new_students)), r.new_count);
                assert_eq!(Some(n(&d.ended_students)), r.ended_count);
                assert_eq!(Some(n(&d.kept_students)), r.kept_count);
                assert_eq!(n(&d.kept_students) + n(&d.ended_students), r.previous_count);
                assert_eq!(n(&d.kept_students) + n(&d.new_students), r.current_count);
                assert!(d.unmatched_students.is_empty());
            }
        }
        // 부서별 합계는 수강 건수와 같다
        if let Some(p) = &v.previous {
            assert_eq!(v.rows.iter().map(|r| r.previous_count).sum::<i64>(), p.enrollments);
            assert_eq!(v.rows.iter().map(|r| r.current_count).sum::<i64>(), v.current.enrollments);
        }
        v
    }

    fn detail(&self, v: &DashCompare, r: &DashDeptRow) -> DashDeptDetail {
        self.db
            .read(|c| {
                dashboard::dept_detail(
                    c,
                    v.workspace.id,
                    v.compare.as_ref().unwrap().id,
                    r.previous_department_id,
                    r.current_department_id,
                )
            })
            .unwrap()
    }
}

/// (이전, 현재, 신규, 종료, 계속)
fn nums(r: &DashDeptRow) -> (i64, i64, i64, i64, i64) {
    (
        r.previous_count,
        r.current_count,
        r.new_count.unwrap(),
        r.ended_count.unwrap(),
        r.kept_count.unwrap(),
    )
}

#[test]
fn 열여덟에서_스물_신규3_종료1_계속17() {
    let t = T::new();
    let (a, b) = t.two();
    let s = t.students(21);
    t.enroll(a, t.dept(a, "로봇과학", "A"), &s[..18]);
    t.enroll(b, t.dept(b, "로봇과학", "A"), &s[1..]);

    let v = t.compare(b, None);
    assert_eq!(v.rows.len(), 1);
    assert_eq!(v.rows[0].label, "로봇과학A");
    assert_eq!(v.rows[0].status, S::Both);
    assert_eq!(nums(&v.rows[0]), (18, 20, 3, 1, 17));

    let d = t.detail(&v, &v.rows[0]);
    let ids = |x: &[dashboard::DashStudent]| x.iter().map(|s| s.id).collect::<Vec<_>>();
    assert_eq!(ids(&d.new_students), s[18..]);
    assert_eq!(ids(&d.ended_students), s[..1]);
    assert_eq!(ids(&d.kept_students), s[1..18]);
}

#[test]
fn 인원은_같아도_구성원이_바뀌면_신규와_종료가_잡힌다() {
    let t = T::new();
    let (a, b) = t.two();
    let s = t.students(22);
    t.enroll(a, t.dept(a, "미술", "A"), &s[..20]);
    t.enroll(b, t.dept(b, "미술", "A"), &s[2..]);
    assert_eq!(nums(&t.compare(b, None).rows[0]), (20, 20, 2, 2, 18));
}

#[test]
fn 한쪽에만_있는_부서도_빠지지_않고_0명_부서는_신규_개설이_아니다() {
    let t = T::new();
    let (a, b) = t.two();
    let s = t.students(3);
    t.enroll(a, t.dept(a, "바둑", ""), &s[..2]);
    t.enroll(b, t.dept(b, "코딩", ""), &s);
    t.dept(a, "미술", "A");
    t.dept(b, "미술", "A");

    let v = t.compare(b, None);
    let got: Vec<_> = v.rows.iter().map(|r| (r.label.as_str(), r.status, nums(r))).collect();
    assert_eq!(
        got,
        vec![
            ("미술A", S::Both, (0, 0, 0, 0, 0)),
            ("바둑", S::PreviousOnly, (2, 0, 0, 2, 0)),
            ("코딩", S::CurrentOnly, (0, 3, 3, 0, 0)),
        ]
    );
}

#[test]
fn 취소는_금액이_남아_있어도_세지_않는다() {
    let t = T::new();
    let (a, b) = t.two();
    let s = t.students(2);
    t.enroll(a, t.dept(a, "미술", "A"), &s);
    let d = t.dept(b, "미술", "A");
    t.enroll(b, d, &s[..1]);
    let cancelled = t.enroll(b, d, &s[1..]);
    t.db.write(|c| {
        c.execute("UPDATE enrollment SET status = 'CANCELLED' WHERE id = ?1", [cancelled])?;
        c.execute(
            "INSERT INTO charge (enrollment_id, item_code, amount) VALUES (?1, 'INSTRUCTOR', 28000)",
            [cancelled],
        )?;
        Ok(())
    })
    .unwrap();

    let v = t.compare(b, None);
    assert_eq!((v.current.students, v.current.enrollments), (1, 1));
    assert_eq!(nums(&v.rows[0]), (2, 1, 0, 1, 1));
}

#[test]
fn 동명이인은_학생_id로_가른다() {
    let t = T::new();
    let (a, b) = t.two();
    let one = t.student("1", 7, "김가람");
    let two = t.student("2", 7, "김가람");
    t.enroll(a, t.dept(a, "미술", "A"), &[one]);
    t.enroll(b, t.dept(b, "미술", "A"), &[two]);

    let v = t.compare(b, None);
    assert_eq!(nums(&v.rows[0]), (1, 1, 1, 1, 0));
    let d = t.detail(&v, &v.rows[0]);
    assert_eq!((d.new_students[0].id, d.ended_students[0].id), (two, one));
}

#[test]
fn 여러_부서를_듣는_학생은_실수강_1명_수강_3건() {
    let t = T::new();
    let (a, b) = t.two();
    let s = t.students(1);
    for name in ["로봇과학", "미술", "방송댄스"] {
        t.enroll(b, t.dept(b, name, "A"), &s);
    }
    t.enroll(a, t.dept(a, "미술", "A"), &s);

    let v = t.compare(b, None);
    assert_eq!((v.current.students, v.current.enrollments), (1, 3));
    let p = v.previous.unwrap();
    assert_eq!((p.students, p.enrollments), (1, 1));
}

#[test]
fn 최초_작업공간은_비교_없이_현재_집계만_준다() {
    let t = T::new();
    let (a, b) = t.two();
    let s = t.students(2);
    t.enroll(a, t.dept(a, "미술", "A"), &s);

    let v = t.compare(a, None);
    assert!(v.compare.is_none() && v.previous.is_none() && v.rows.is_empty());
    assert!(!v.compare_is_later);
    assert_eq!((v.current.students, v.current.enrollments), (2, 2));

    // 뒤 작업공간도 직접 고르면 견줄 수 있고, 뒤라는 것을 알려 준다
    assert_eq!(v.candidates.iter().map(|w| w.id).collect::<Vec<_>>(), vec![b]);
    assert!(t.compare(a, Some(b)).compare_is_later);
}

#[test]
fn 직전_작업공간은_이름이나_만든_차례가_아니라_날짜로_정한다() {
    let t = T::new();
    let nov = t.ws("가 11월", "2026-11-01", "2026-11-30");
    let sep = t.ws("다 9월", "2026-09-01", "2026-09-30");
    let oct = t.ws("나 10월", "2026-10-01", "2026-10-31");
    // 시작일이 같으면 종료일, 그것도 같으면 id
    let oct_short = t.ws("하 10월 특강", "2026-10-01", "2026-10-15");
    let oct_twin = t.ws("10월 2", "2026-10-01", "2026-10-31");

    let prev = |ws| t.compare(ws, None).compare.map(|w| w.id);
    assert_eq!(prev(sep), None);
    assert_eq!(prev(oct_short), Some(sep));
    assert_eq!(prev(oct), Some(oct_short));
    assert_eq!(prev(oct_twin), Some(oct));
    assert_eq!(prev(nov), Some(oct_twin));

    let v = t.compare(nov, Some(sep));
    assert_eq!(v.compare.unwrap().id, sep);
    assert!(!v.compare_is_later);
}

#[test]
fn 다른_학년도나_자기_자신과는_비교하지_않는다() {
    let t = T::new();
    let (a, _) = t.two();
    let other = t
        .db
        .write(|c| {
            let y = repo::year::create_year(c, 2027, "2027학년도")?;
            repo::year::create_workspace(
                c,
                y,
                &WorkspaceInput {
                    name: "3월".into(),
                    start_date: "2027-03-01".into(),
                    end_date: "2027-03-31".into(),
                    note: None,
                },
            )
        })
        .unwrap();
    assert_eq!(t.try_compare(a, Some(a)).unwrap_err().code, "INVALID");
    assert_eq!(t.try_compare(a, Some(other)).unwrap_err().code, "INVALID");
    assert_eq!(t.try_compare(other, None).unwrap().compare, None);
}

#[test]
fn 짝이_모호한_부서는_잇지_않고_확인_필요로_둔다() {
    let t = T::new();
    let (a, b) = t.two();
    let s = t.students(4);
    // 표시명은 같은데 나눈 자리가 다르다
    t.enroll(a, t.dept(a, "로봇과학", "A"), &s[..2]);
    t.enroll(b, t.dept(b, "로봇과학A", ""), &s[..3]);
    // 빈칸을 빼면 한쪽에 둘이 된다
    t.enroll(a, t.dept(a, "미술", ""), &s[..1]);
    t.enroll(b, t.dept(b, "미술", ""), &s[..1]);
    t.enroll(b, t.dept(b, " 미술", ""), &s[1..2]);
    // 앞뒤 빈칸만 다르고 하나씩이면 같은 부서다
    t.enroll(a, t.dept(a, "바둑 ", "B"), &s[..1]);
    t.enroll(b, t.dept(b, "바둑", " B"), &s[..1]);
    // 이름이 비슷할 뿐이면 서로 다른 부서다
    t.dept(a, "방송댄스", "A");
    t.dept(b, "방송 댄스", "A");

    let v = t.compare(b, None);
    let count = |st| v.rows.iter().filter(|r| r.status == st).count();
    assert_eq!(count(S::Check), 5);
    assert_eq!(count(S::Both), 1);
    assert_eq!((count(S::PreviousOnly), count(S::CurrentOnly)), (1, 1));
    assert!(v
        .rows
        .iter()
        .filter(|r| r.status == S::Check)
        .all(|r| r.previous_department_id.is_some() != r.current_department_id.is_some()));
}

#[test]
fn 양쪽에_같은_부서가_그대로_있으면_표시명이_겹쳐도_각각_잇는다() {
    let t = T::new();
    let (a, b) = t.two();
    for ws in [a, b] {
        t.dept(ws, "로봇", "A");
        t.dept(ws, "로봇A", "");
    }
    let v = t.compare(b, None);
    assert_eq!(v.rows.len(), 2);
    assert!(v.rows.iter().all(|r| r.status == S::Both));
}

#[test]
fn 명단은_학생_정렬_규칙을_따른다() {
    let t = T::new();
    let (a, b) = t.two();
    let c10 = t.student("10", 1, "가");
    let c2 = t.student("2", 5, "나");
    let c2b = t.student("2", 3, "다");
    let ga = t.student("가", 1, "라");
    t.dept(a, "미술", "A");
    t.enroll(b, t.dept(b, "미술", "A"), &[ga, c10, c2, c2b]);
    let v = t.compare(b, None);
    let d = t.detail(&v, &v.rows[0]);
    let ids: Vec<_> = d.new_students.iter().map(|s| s.id).collect();
    assert_eq!(ids, vec![c2b, c2, c10, ga]);
}
