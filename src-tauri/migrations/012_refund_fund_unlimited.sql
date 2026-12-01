-- 재원별 환불 · 자유수강권 무제한 (v0.1.13)
--
-- ## 재원별 환불 (billing_adjustment_fund)
--
-- 환불 기록(billing_adjustment, kind = 'REFUND')의 항목별 환불액 가운데 **지원금에서
-- 돌려준 몫**만 적는다. 수익자 몫은 저장하지 않는다 — `항목 환불액 − Σ 지원금 몫` 이다.
-- 줄이 없으면 예전과 똑같이 '수익자 우선'으로 정산한다(기존 결과가 바뀌지 않는다).
--
-- 금액 모델은 그대로다. 학생이 최종으로 내는 돈은 여전히 charge 하나이고, 이 표는
-- 줄어든 charge 를 **어느 재원의 감소로 볼지**만 정한다. 그래서 총액이 두 번 줄지 않는다.
--
-- 정산 배분을 바꾸므로 넣기 · 고치기 · 지우기가 그 작업공간의 정산을 낡음으로 만든다.
-- 환불 기록을 지우면 CASCADE 로 함께 사라진다(지우는 코드가 먼저 이 줄을 지워
-- 낡음 표시가 확실히 남게 한다).
--
-- ## 무제한 (support_grant.unlimited)
--
-- 학생별 예외 한도에 '무제한'을 둔다. 연간 예외(period_id IS NULL)에만 쓴다.
-- 큰 숫자를 한도로 넣지 않는다 — 화면 · Excel 에 '무제한'으로 나와야 하기 때문이다.
-- support_grant 에는 이미 학년도 자료판 트리거가 있어 바꾸면 정산이 낡음이 된다.
-- settlement_budget.unlimited 는 그 정산 때 무제한이었는지를 스냅샷으로 남긴다.
--
-- 기존 표 · 기존 트리거는 고치지 않는다.

ALTER TABLE support_grant ADD COLUMN unlimited INTEGER NOT NULL DEFAULT 0
  CHECK (unlimited IN (0, 1));

ALTER TABLE settlement_budget ADD COLUMN unlimited INTEGER NOT NULL DEFAULT 0
  CHECK (unlimited IN (0, 1));

CREATE TABLE billing_adjustment_fund (
  id            INTEGER PRIMARY KEY,
  adjustment_id INTEGER NOT NULL REFERENCES billing_adjustment(id) ON DELETE CASCADE,
  item_code     TEXT    NOT NULL REFERENCES cost_item(code),
  fund          TEXT    NOT NULL CHECK (fund IN ('VOUCHER', 'FREE_VOUCHER')),
  amount        INTEGER NOT NULL CHECK (amount > 0)
);
CREATE UNIQUE INDEX billing_adj_fund_uq ON billing_adjustment_fund(adjustment_id, item_code, fund);

CREATE TRIGGER ws_bump_adjfund_i AFTER INSERT ON billing_adjustment_fund BEGIN
  UPDATE workspace SET data_version = data_version + 1
   WHERE id = (SELECT workspace_id FROM billing_adjustment WHERE id = NEW.adjustment_id);
END;
CREATE TRIGGER ws_bump_adjfund_u AFTER UPDATE ON billing_adjustment_fund BEGIN
  UPDATE workspace SET data_version = data_version + 1
   WHERE id = (SELECT workspace_id FROM billing_adjustment WHERE id = NEW.adjustment_id);
END;
CREATE TRIGGER ws_bump_adjfund_d AFTER DELETE ON billing_adjustment_fund BEGIN
  UPDATE workspace SET data_version = data_version + 1
   WHERE id = (SELECT workspace_id FROM billing_adjustment WHERE id = OLD.adjustment_id);
END;
