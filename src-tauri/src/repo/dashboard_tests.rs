//! 대시보드 비교 시험. 학생은 모두 가명이다.

use rusqlite::params;

use super::dashboard::{self, DashCompare, DashDeptDetail, DashDeptRow, DashDeptStatus as S, DashPattern as P};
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

    fn try_compare(&self, ws: i64, others: Option<&[i64]>) -> AppResult<DashCompare> {
        self.db.read(|c| dashboard::compare(c, ws, others))
    }

    /// 비교하고, **모든 줄**의 상세 명단이 요약과 같은지 함께 확인한다.
    fn compare(&self, ws: i64, others: Option<&[i64]>) -> DashCompare {
        let v = self.try_compare(ws, others).unwrap();
        let end = v.periods.len() - 1;
        for r in &v.rows {
            let d = self.detail(&v, r).line;
            let n = |x: &[dashboard::DashStudent]| x.len() as i64;
            if r.status == S::Check || end == 0 {
                assert_eq!((r.delta, r.new_count, r.ended_count, r.kept_count), (None, None, None, None));
                assert_eq!(n(&d.roster), r.counts.iter().flatten().sum::<i64>());
                assert!(d.history.is_empty());
            } else {
                let (first, last) = (r.counts[0].unwrap_or(0), r.counts[end].unwrap_or(0));
                assert_eq!(r.delta, Some(last - first));
                assert_eq!(Some(n(&d.new_students)), r.new_count);
                assert_eq!(Some(n(&d.ended_students)), r.ended_count);
                assert_eq!(Some(n(&d.kept_students)), r.kept_count);
                assert_eq!(n(&d.kept_students) + n(&d.ended_students), first);
                assert_eq!(n(&d.kept_students) + n(&d.new_students), last);
                for (i, c) in r.counts.iter().enumerate() {
                    let on = d.history.iter().filter(|h| h.attended[i]).count() as i64;
                    assert_eq!(on, c.unwrap_or(0));
                }
                assert!(d.roster.is_empty());
            }
        }
        // 부서별 합계는 수강 건수와 같다
        for (i, t) in v.totals.iter().enumerate() {
            let sum = v.rows.iter().filter_map(|r| r.counts[i]).sum::<i64>();
            assert_eq!(sum, t.enrollments);
            let open = v.rows.iter().filter(|r| r.counts[i].is_some()).count() as i64;
            assert_eq!(open, t.departments);
        }
        v
    }

    fn detail(&self, v: &DashCompare, r: &DashDeptRow) -> DashDeptDetail {
        let (ws, others) = v.periods.split_last().unwrap();
        let others: Vec<i64> = others.iter().map(|w| w.id).collect();
        self.db
            .read(|c| dashboard::dept_detail(c, ws.id, &others, r.key))
            .unwrap()
    }
}

fn ids(x: &[dashboard::DashStudent]) -> Vec<i64> {
    x.iter().map(|s| s.id).collect()
}

/// (실수강 학생 수, 수강 건수)
fn total(v: &DashCompare, i: usize) -> (i64, i64) {
    (v.totals[i].students, v.totals[i].enrollments)
}

/// (이전, 현재, 신규, 종료, 계속)
fn nums(r: &DashDeptRow) -> (i64, i64, i64, i64, i64) {
    (
        r.counts[0].unwrap_or(0),
        r.counts[r.counts.len() - 1].unwrap_or(0),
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

    let d = t.detail(&v, &v.rows[0]).line;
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
    assert_eq!(total(&v, 1), (1, 1));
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
    let d = t.detail(&v, &v.rows[0]).line;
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
    assert_eq!((total(&v, 0), total(&v, 1)), ((1, 1), (1, 3)));
}

#[test]
fn 최초_작업공간은_비교_없이_현재_집계만_준다() {
    let t = T::new();
    let (a, b) = t.two();
    let s = t.students(2);
    t.enroll(a, t.dept(a, "미술", "A"), &s);

    // 직전이 없을 때와 일부러 모두 해제했을 때가 같다
    for (ws, pick) in [(a, None), (a, Some(&[][..]))] {
        let v = t.compare(ws, pick);
        assert_eq!(v.periods.len(), 1);
        assert!(v.candidates.is_empty());
        assert_eq!(total(&v, 0), (2, 2));
        assert_eq!((v.rows[0].counts.clone(), v.rows[0].changed), (vec![Some(2)], false));
    }
    let v = t.compare(b, Some(&[]));
    assert_eq!((v.periods[0].id, v.periods.len(), v.candidates.len()), (b, 1, 1));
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

    let prev = |ws| {
        let v = t.compare(ws, None);
        (v.periods.len() == 2).then(|| v.periods[0].id)
    };
    assert_eq!(prev(sep), None);
    assert_eq!(prev(oct_short), Some(sep));
    assert_eq!(prev(oct), Some(oct_short));
    assert_eq!(prev(oct_twin), Some(oct));
    assert_eq!(prev(nov), Some(oct_twin));

    // 고른 차례·중복과 상관없이 날짜순이고 후보도 앞선 것만이다
    let v = t.compare(oct_twin, Some(&[oct, sep, oct, oct_short]));
    let at = |x: &[dashboard::DashWorkspace]| x.iter().map(|w| w.id).collect::<Vec<_>>();
    assert_eq!(at(&v.periods), vec![sep, oct_short, oct, oct_twin]);
    assert_eq!(at(&v.candidates), vec![sep, oct_short, oct]);
}

#[test]
fn 다른_학년도_자기_자신_뒤_작업공간과는_비교하지_않는다() {
    let t = T::new();
    let (a, b) = t.two();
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
    for bad in [a, b, other] {
        assert_eq!(t.try_compare(a, Some(&[bad])).unwrap_err().code, "INVALID");
    }
    assert_eq!(t.try_compare(other, None).unwrap().periods.len(), 1);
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
        .all(|r| r.changed && r.counts.iter().flatten().count() == 1));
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
    assert_eq!(ids(&t.detail(&v, &v.rows[0]).line.new_students), vec![c2b, c2, c10, ga]);
}

/// 9 · 10 · 11 · 12월
fn four(t: &T) -> [i64; 4] {
    [9, 10, 11, 12].map(|m| t.ws(&format!("2026년 {m}월"), &format!("2026-{m:02}-01"), &format!("2026-{m:02}-28")))
}

#[test]
fn 증감은_고른_것_가운데_가장_오래된_때와_현재를_견준다() {
    let t = T::new();
    let w = four(&t);
    let s = t.students(22);
    for (ws, n) in w.iter().zip([18, 20, 19, 22]) {
        t.enroll(*ws, t.dept(*ws, "로봇과학", "A"), &s[..n]);
    }
    let v = t.compare(w[3], Some(&[w[2], w[0], w[1]]));
    assert_eq!(v.rows[0].counts, [18, 20, 19, 22].map(Some));
    assert_eq!((v.rows[0].delta, v.rows[0].new_count, v.rows[0].ended_count), (Some(4), Some(4), Some(0)));
    // 9월을 빼면 10월 대비
    assert_eq!(t.compare(w[3], Some(&w[1..3])).rows[0].delta, Some(2));
    // 고르지 않은 가운데는 열에도 이력에도 없다
    let v = t.compare(w[3], Some(&[w[1]]));
    assert_eq!(v.rows[0].counts, [20, 22].map(Some));
    assert!(t.detail(&v, &v.rows[0]).line.history.iter().all(|h| h.attended.len() == 2));
}

#[test]
fn 가운데에서만_움직인_부서도_변동으로_잡는다() {
    let t = T::new();
    let w = four(&t);
    let s = t.students(4);
    let put = |name: &str, plan: [Option<&[i64]>; 4]| {
        for (ws, on) in w.iter().zip(plan) {
            if let Some(on) = on {
                t.enroll(*ws, t.dept(*ws, name, ""), on);
            }
        }
    };
    put("가 그대로", [Some(&s[..2]); 4]);
    // 최초·현재는 같은데 가운데에 한 명이 들렀다 나갔다
    put("나 들름", [Some(&s[..2]), Some(&s[..3]), Some(&s[..2]), Some(&s[..2])]);
    // 인원은 늘 같은데 1번이 쉬고 3번이 대신 들었다
    put("다 교대", [Some(&s[..2]), Some(&s[1..3]), Some(&s[..2]), Some(&s[..2])]);
    put("라 가운데만", [None, Some(&s[..1]), None, None]);
    put("마 쉼", [Some(&s[..1]), None, Some(&[]), Some(&s[..1])]);
    put("바 신설", [None, Some(&s[..1]), Some(&s[..1]), Some(&s[..2])]);
    put("사 폐강", [Some(&s[..1]), Some(&s[..1]), None, None]);

    let v = t.compare(w[3], Some(&w[..3]));
    let got: Vec<_> = v.rows.iter().map(|r| (r.status, r.delta.unwrap(), r.changed)).collect();
    assert_eq!(
        got,
        vec![
            (S::Both, 0, false),
            (S::Both, 0, true),
            (S::Both, 0, true),
            (S::MiddleOnly, 0, true),
            (S::Paused, 0, true),
            (S::CurrentOnly, 2, true),
            (S::PreviousOnly, -1, true),
        ]
    );
    // 운영하지 않은 때와 0명인 때를 가른다
    assert_eq!(v.rows[4].counts, vec![Some(1), None, Some(0), Some(1)]);

    let of = |i: usize| {
        let d = t.detail(&v, &v.rows[i]).line;
        d.history.iter().map(|h| (h.student.id, h.pattern)).collect::<Vec<_>>()
    };
    assert_eq!(of(1), vec![(s[0], P::All), (s[1], P::All), (s[2], P::Middle)]);
    assert_eq!(of(2), vec![(s[0], P::Resumed), (s[1], P::All), (s[2], P::Middle)]);
    // 가운데를 고르지 않으면 그 변동은 알 수 없다
    assert!(!t.compare(w[3], Some(&[w[0]])).rows[1].changed);
}

#[test]
fn 수강_유형은_모든_모양을_하나로_가른다() {
    let of = |s: &str| P::of(&s.chars().map(|c| c == '1').collect::<Vec<_>>());
    for (p, want) in [
        ("1111", P::All),
        ("0011", P::New),
        ("1100", P::Ended),
        ("0110", P::Middle),
        ("0101", P::Resumed),
        ("1011", P::Resumed),
        ("1010", P::Resumed),
        ("1001", P::Resumed),
        ("01", P::New),
        ("10", P::Ended),
    ] {
        assert_eq!(of(p), want, "{p}");
    }
    // 정의대로 따로 판정해도 꼭 하나만 맞고 결과가 같다
    for bits in 1u32..64 {
        let s = format!("{bits:06b}");
        let gap = s.trim_matches('0').contains('0');
        let (a, z) = (s.starts_with('1'), s.ends_with('1'));
        let rules = [
            (!gap && a && z, P::All),
            (!gap && !a && z, P::New),
            (!gap && a && !z, P::Ended),
            (!gap && !a && !z, P::Middle),
            (gap, P::Resumed),
        ];
        let hit: Vec<_> = rules.iter().filter(|r| r.0).map(|r| r.1).collect();
        assert_eq!(hit, vec![of(&s)], "{s}");
    }
}

#[test]
fn 셋_이상에서_한_곳이라도_어긋나면_묶음_모두_확인_필요다() {
    let t = T::new();
    let w = four(&t);
    let s = t.students(2);
    t.enroll(w[0], t.dept(w[0], "로봇", "A"), &s);
    t.enroll(w[1], t.dept(w[1], "로봇A", ""), &s[..1]);
    t.enroll(w[3], t.dept(w[3], "로봇", "A"), &s);
    let v = t.compare(w[3], Some(&w[..3]));
    assert_eq!(v.rows.len(), 3);
    assert!(v.rows.iter().all(|r| r.status == S::Check && r.delta.is_none()));
    // 어긋난 10월을 빼면 이어진다
    let v = t.compare(w[3], Some(&[w[0], w[2]]));
    assert_eq!((v.rows.len(), v.rows[0].status), (1, S::Paused));
}

#[test]
fn 이름이_같은_작업공간은_기간으로_가른다() {
    let t = T::new();
    t.ws("특강", "2026-07-01", "2026-07-31");
    let b = t.ws("특강", "2026-08-01", "2026-08-31");
    let v = t.compare(b, None);
    assert_eq!(v.periods[0].label, "특강 (2026-07-01~2026-07-31)");
    assert_ne!(v.periods[0].label, v.periods[1].label);
}
