-- 부서별 수강료 자동 계산 설정 (v0.1.15)
--
-- ## 금액이 아니라 '계산 방법'만 적는다
--
-- 계산 결과는 저장하지 않는다. 수업 횟수와 차시는 `작업공간 기간 + 부서 요일 +
-- 휴업일 + 수업일 예외` 에서 늘 다시 세고(맞춤형 강사료와 같은 셈), 사람이 확정했을
-- 때만 `department_fee`(부서 기준금액)에 반영한다. 학생이 실제로 내는 `charge` 는
-- 여기서 바뀌지 않는다.
--
-- ## 줄이 없으면 수기 입력이다
--
-- 기존 부서에는 줄이 하나도 없으므로 모두 예전처럼 수기 입력으로 남는다. 업데이트만
-- 으로 금액이 바뀌지 않는다.
--
-- ## 자료판 트리거를 걸지 않는다
--
-- 단가를 고쳤다고 정산이 낡음이 되지 않는다. 실제 금액이 바뀌는 것은
-- `department_fee` · `charge` 를 고칠 때이고, 그 트리거는 이미 있다.
--
-- 기존 표 · 기존 트리거는 고치지 않는다.

CREATE TABLE dept_fee_rule (
  department_id INTEGER NOT NULL REFERENCES department(id) ON DELETE CASCADE,
  item_code     TEXT    NOT NULL REFERENCES cost_item(code),
  -- PER_SESSION 1차시당 · PER_TWO_SESSIONS 2차시당 · PER_CLASS 수업 1회당
  unit          TEXT    NOT NULL CHECK (unit IN ('PER_SESSION', 'PER_TWO_SESSIONS', 'PER_CLASS')),
  unit_price    INTEGER NOT NULL CHECK (unit_price > 0),
  PRIMARY KEY (department_id, item_code)
) WITHOUT ROWID;

-- 요일별 1회 차시. 수업 요일 자체는 `department.days` 하나가 원본이다 — 여기에는 그
-- 요일에 몇 차시를 하는지만 적는다. 맞춤형 강사료의 기본 차시(custom_sessions)와는
-- 다른 값이다: 그쪽은 강사 지급액, 이쪽은 학생 수강료를 셈하는 데 쓴다.
CREATE TABLE dept_day_sessions (
  department_id INTEGER NOT NULL REFERENCES department(id) ON DELETE CASCADE,
  day           TEXT    NOT NULL CHECK (day IN ('월', '화', '수', '목', '금', '토', '일')),
  sessions      INTEGER NOT NULL CHECK (sessions BETWEEN 1 AND 20),
  PRIMARY KEY (department_id, day)
) WITHOUT ROWID;
