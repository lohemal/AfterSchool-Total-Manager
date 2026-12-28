-- 학생 연락처 · 수강 변동 안내 (v0.1.16)
--
-- ## 회계와 무관하다
--
-- 연락처 수정도 안내 완료 처리도 금액을 바꾸지 않는다. 그래서 자료판 트리거를 걸지
-- 않는다. `student` 의 기존 트리거는 학년이 바뀔 때만 돌므로 연락처를 고쳐도 정산은
-- 그대로 최신이다. 칸 더하기는 UPDATE 가 아니라서 이 갱신 자체로도 트리거가 돌지 않는다.
--
-- 기존 학생의 연락처는 빈 칸으로 시작한다. 전화번호는 앞자리 0 이 있으므로 글자로 둔다.

ALTER TABLE student ADD COLUMN phone  TEXT NOT NULL DEFAULT '';
ALTER TABLE student ADD COLUMN phone2 TEXT NOT NULL DEFAULT '';

-- 운영 중 실제로 일어난 수강 추가·취소 하나가 한 줄이다.
--
-- `change_log` 를 다시 쓰지 않는 까닭: 그쪽은 최초 명단 등록과 운영 중 추가를 가르지
-- 않고, 어느 수강인지도 글자로만 남아 있다. 과거 이력에서 줄을 만들지 않는다 —
-- 업데이트하자마자 이미 안내가 끝난 학생이 모두 '미안내'로 뜨면 쓸 수 없다.
--
-- 학생·부서 이름과 연락처, 만든 문자는 저장하지 않는다. 볼 때 원본에서 읽는다.
CREATE TABLE enroll_notice (
  id            INTEGER PRIMARY KEY,
  workspace_id  INTEGER NOT NULL REFERENCES workspace(id)  ON DELETE CASCADE,
  student_id    INTEGER NOT NULL REFERENCES student(id)    ON DELETE CASCADE,
  department_id INTEGER NOT NULL REFERENCES department(id) ON DELETE CASCADE,
  -- 참고용. 명단을 통째로 지우면 번호가 다시 쓰일 수 있어 외래키로 묶지 않는다
  enrollment_id INTEGER NOT NULL,
  kind          TEXT    NOT NULL CHECK (kind IN ('ADD', 'CANCEL')),
  at            TEXT    NOT NULL DEFAULT (datetime('now', 'localtime')),
  -- PENDING 미안내 · DONE 안내 완료 · SKIP 안내 불필요 · HELD 기능을 숨긴 동안 생긴 변동
  status        TEXT    NOT NULL DEFAULT 'PENDING'
                CHECK (status IN ('PENDING', 'DONE', 'SKIP', 'HELD')),
  -- 사람이 완료로 처리한 시각. 실제 전송 시각이 아니다
  done_at       TEXT,
  CHECK ((status = 'DONE') = (done_at IS NOT NULL))
);
CREATE INDEX enroll_notice_ws_ix  ON enroll_notice(workspace_id, status);
CREATE INDEX enroll_notice_key_ix ON enroll_notice(student_id, department_id, id);
