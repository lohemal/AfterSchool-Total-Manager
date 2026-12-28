//! 전화번호 정리 — 학생 연락처 (v0.1.16).
//!
//! 번호를 **짐작해서 고치지 않는다.** 자릿수까지 맞아 분명히 읽히는 번호만 하이픈
//! 꼴로 맞추고, 전화번호로 쓸 만하지만 다 읽히지 않는 글은 적은 그대로 둔다.
//! 앞자리 0 은 어디에서도 붙이지 않는다.
//!
//! 오류 문구에 입력한 번호를 넣지 않는다 — 로그로 새지 않게.

/// 저장할 꼴로 다듬는다. 빈 글은 '등록하지 않음'이라 그대로 빈 글이다.
pub fn normalize(raw: &str) -> Result<String, String> {
    let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Ok(text);
    }
    if let Some(v) = canonical(&text) {
        return Ok(v);
    }
    if usable(&text) {
        return Ok(text);
    }
    Err("전화번호로 읽을 수 없습니다. 숫자와 하이픈으로 적어 주세요. (예: 010-0000-0000)".into())
}

/// Excel 칸 하나를 읽은 결과.
#[derive(Debug, PartialEq, Eq)]
pub enum FromExcel {
    /// 빈 칸 — 기존 연락처를 그대로 둔다
    Keep,
    Set(String),
    /// 사람이 봐야 한다 — 기존 연락처를 그대로 둔다
    Review(&'static str),
}

/// Excel 은 번호를 숫자로 바꾸며 앞자리 0 을 지운다. 읽기 라이브러리(calamine)가
/// 셀의 표시형식을 알려 주지 않아 되살릴 근거가 없으므로 검토로 돌린다.
pub fn from_excel(raw: &str) -> FromExcel {
    if raw.trim().is_empty() {
        return FromExcel::Keep;
    }
    match normalize(raw) {
        Err(_) => FromExcel::Review("전화번호로 읽을 수 없습니다"),
        Ok(v) if zero_lost(&v) => FromExcel::Review("앞자리 0이 빠진 것으로 보입니다"),
        Ok(v) => FromExcel::Set(v),
    }
}

/// 숫자만 있는데 0 으로 시작하지 않거나, 0 을 붙이면 휴대전화가 되는 글.
/// (`1588-0000` 처럼 정리된 대표번호는 하이픈이 있어 걸리지 않는다)
fn zero_lost(v: &str) -> bool {
    let digits = digits_of(v);
    if v.starts_with('+') || digits.starts_with('0') {
        return false;
    }
    digits.len() == v.len()
        || (digits.starts_with('1') && canonical(&format!("0{digits}")).is_some())
}

fn digits_of(v: &str) -> String {
    v.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// 자릿수까지 맞는 국내 번호면 하이픈 꼴로.
fn canonical(text: &str) -> Option<String> {
    if !text
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | '(' | ')' | ' '))
    {
        return None;
    }
    let d = digits_of(text);
    let n = d.len();
    let head = |k: usize| d.get(..k).unwrap_or("");

    // (앞자리, 가운데) 길이. 나머지는 언제나 넉 자리다.
    let (a, b) = match (head(3), n) {
        ("010" | "070", 11) => (3, 4),
        ("011" | "016" | "017" | "018" | "019" | "080", 10 | 11) => (3, n - 7),
        (
            "031" | "032" | "033" | "041" | "042" | "043" | "044" | "051" | "052" | "053" | "054"
            | "055" | "061" | "062" | "063" | "064",
            10 | 11,
        ) => (3, n - 7),
        // 0502 ~ 0508 안심·평생번호
        ("050", 11 | 12) => (4, n - 8),
        _ if head(2) == "02" && (n == 9 || n == 10) => (2, n - 6),
        // 1588 같은 대표번호
        _ if matches!(head(2), "15" | "16" | "18") && n == 8 => {
            return Some(format!("{}-{}", &d[..4], &d[4..]))
        }
        _ => return None,
    };
    Some(format!("{}-{}-{}", &d[..a], &d[a..a + b], &d[a + b..]))
}

/// 전화번호로 쓸 만한가 — 숫자가 넉넉하고, 그 밖에는 번호에 쓰는 글자뿐이다.
fn usable(text: &str) -> bool {
    let lower = text.to_lowercase();
    let rest = lower.replace("내선", "").replace("교환", "").replace("ext", "");
    let n = digits_of(&rest).len();
    (7..=20).contains(&n)
        && text.chars().count() <= 30
        && rest.chars().all(|c| {
            c.is_ascii_digit() || matches!(c, '-' | '.' | '(' | ')' | ' ' | '+' | ',' | '#' | '~')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 읽히는_번호는_하이픈_꼴로_맞춘다() {
        for (raw, want) in [
            ("01000000001", "010-0000-0001"),
            (" 010 0000 0001 ", "010-0000-0001"),
            ("010.0000.0001", "010-0000-0001"),
            ("0110000001", "011-000-0001"),
            ("020000001", "02-000-0001"),
            ("02)0000-0001", "02-0000-0001"),
            ("(031)0000001", "031-000-0001"),
            ("07000000001", "070-0000-0001"),
            ("050500000001", "0505-0000-0001"),
            ("15880001", "1588-0001"),
            ("", ""),
            ("  ", ""),
        ] {
            assert_eq!(normalize(raw).as_deref(), Ok(want), "{raw}");
        }
    }

    #[test]
    fn 다_읽히지_않아도_쓸_만하면_적은_그대로_둔다() {
        for raw in ["02-0000-0001 내선 12", "+82 10-0000-0001", "000-0001", "1000000001"] {
            assert_eq!(normalize(raw).as_deref(), Ok(raw));
        }
    }

    #[test]
    fn 번호가_아닌_글은_막고_입력값을_되풀이하지_않는다() {
        for raw in ["없음", "어머니", "123", "010-0000-0001 어머니"] {
            let e = normalize(raw).unwrap_err();
            assert!(!e.contains(raw), "오류 문구에 입력값이 들어 있다");
        }
    }

    #[test]
    fn 엑셀에서_앞자리_0이_사라진_번호는_되살리지_않고_검토로_돌린다() {
        assert_eq!(from_excel(" "), FromExcel::Keep);
        assert_eq!(from_excel("01000000001"), FromExcel::Set("010-0000-0001".into()));
        assert_eq!(from_excel("15880001"), FromExcel::Set("1588-0001".into()));
        assert_eq!(from_excel("+82 10-0000-0001"), FromExcel::Set("+82 10-0000-0001".into()));
        for raw in ["1000000001", "10-0000-0001", "310000001", "20000001", "없음"] {
            assert!(matches!(from_excel(raw), FromExcel::Review(_)), "{raw}");
        }
    }
}
