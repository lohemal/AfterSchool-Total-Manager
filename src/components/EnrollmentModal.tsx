/**
 * 수강 추가 / 수정 팝업 (요구사항 §15).
 *
 * 추가는 학생과 부서를 고르고, 부서에 설정된 기준 수강료를 **미리 보여 준 뒤**
 * 저장한다. 수정은 금액만 고친다 — 학생과 부서는 식별정보이므로 바꾸지 않는다
 * (부서를 옮기려면 취소하고 새로 등록한다).
 */

import { useMutation, useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'

import { api, errorMessage } from '@/ipc/api'
import type { Department, Enrollment, Fee } from '@/ipc/types'
import { deltaOf } from '@/lib/delta'
import { won } from '@/lib/format'
import { useApp } from '@/lib/useApp'

import { AdjustmentToggle, adjustmentOf, todayISO } from './AdjustmentToggle'
import { DeltaChoice, deltaChoiceReady, type DeltaChoiceValue } from './DeltaChoice'

import { Modal } from './Modal'
import type { NoticeAction } from './NoticeCompose'
import { StudentPicker } from './StudentPicker'
import { useToast } from './Toast'
import { Button, Field, Input, MoneyInput, Notice, Select } from './ui'

export function EnrollmentModal({
  value,
  departments,
  onClose,
  onSaved,
  noticeAction,
}: {
  /** null이면 새로 추가 */
  value: Enrollment | null
  departments: Department[]
  onClose: () => void
  onSaved: () => void
  /** [안내 문자 작성] 단추. 기능을 숨겼으면 없다 */
  noticeAction?: NoticeAction
}) {
  const app = useApp()
  const toast = useToast()
  const items = app.boot.costItems

  const [studentId, setStudentId] = useState<number | null>(value?.studentId ?? null)
  const [departmentId, setDepartmentId] = useState<number | null>(value?.departmentId ?? null)
  const [fees, setFees] = useState<Fee[]>(
    value
      ? items.map((it) => ({
          itemCode: it.code,
          amount: value.fees.find((f) => f.itemCode === it.code)?.amount ?? 0,
        }))
      : items.map((it) => ({ itemCode: it.code, amount: 0 })),
  )
  const [reason, setReason] = useState('')
  const [touched, setTouched] = useState(false)

  // 추가징수 대상 (v0.1.5). 새로 추가할 때만 쓴다 — 금액만 고치는 것은
  // 최초 징수 이후의 행정처리가 아니다.
  const [addCharge, setAddCharge] = useState(false)
  const [occurredOn, setOccurredOn] = useState(todayISO())
  const [adjNote, setAdjNote] = useState('')
  // 수강 변동 안내 대상 (v0.1.16). 최초 명단을 손으로 넣을 때만 끈다
  const [notify, setNotify] = useState(true)

  // 부서를 고르면 그 부서의 기준 수강료를 불러와 보여 준다.
  const base = useQuery({
    queryKey: ['dept-base-fees', departmentId],
    queryFn: () => api.departmentBaseFees(departmentId!),
    enabled: departmentId !== null,
  })

  useEffect(() => {
    // 새로 추가할 때만 기준금액을 채운다. 손으로 고친 뒤에는 덮지 않는다.
    if (value || !base.data || touched) return
    setFees(
      items.map((it) => ({
        itemCode: it.code,
        amount: base.data.find((f) => f.itemCode === it.code)?.amount ?? 0,
      })),
    )
  }, [base.data, items, value, touched])

  const total = fees.reduce((s, f) => s + f.amount, 0)
  const baseTotal = (base.data ?? []).reduce((s, f) => s + f.amount, 0)
  const differs = departmentId !== null && base.data !== undefined && total !== baseTotal

  // 차액 추가징수·환불 (v0.1.9). 수강중인 건의 금액을 고칠 때만 묻는다 —
  // 취소한 건은 이미 '취소 환불' 기록이 있어, 거기 차액을 또 적으면 두 번 셈된다.
  const [delta, setDelta] = useState<DeltaChoiceValue>({
    register: false,
    occurredOn: todayISO(),
    note: '',
  })
  const ds = value
    ? deltaOf(
        value.fees,
        fees,
        items.map((it) => it.code),
      )
    : null
  const canRegister = value?.status === 'ACTIVE' && (ds?.changed ?? false)

  const save = useMutation({
    mutationFn: async () => {
      if (value) {
        if (canRegister && delta.register) {
          // 금액 수정과 기록이 한 트랜잭션이다 — 둘 중 하나만 남지 않는다.
          await api.enrollmentUpdateFeesDelta(value.id, fees, reason, {
            register: true,
            occurredOn: delta.occurredOn || null,
            note: delta.note,
          })
        } else {
          // '금액만 수정' 은 v0.1.8 까지와 똑같은 길이다.
          await api.enrollmentUpdateFees(value.id, fees, reason)
        }
        return null
      }
      if (!studentId) throw { code: 'INVALID', message: '학생을 골라 주세요.' }
      if (!departmentId) throw { code: 'INVALID', message: '부서를 골라 주세요.' }
      return api.enrollmentCreate(
        app.workspaceId!,
        { studentId, departmentId, fees, reason: reason || undefined },
        adjustmentOf(addCharge, occurredOn, adjNote),
        notify,
      )
    },
    onSuccess: (newId) => {
      toast.ok(
        value
          ? canRegister && delta.register
            ? '금액을 고치고 차액을 추가징수·환불 대상으로 등록했습니다.'
            : '금액을 저장했습니다.'
          : addCharge
            ? '수강을 등록하고 추가징수 대상으로 넣었습니다.'
            : '수강을 등록했습니다.',
        newId !== null && notify ? noticeAction?.(newId) : undefined,
      )
      onSaved()
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  function setFee(code: string, amount: number) {
    setTouched(true)
    setFees((prev) => prev.map((f) => (f.itemCode === code ? { ...f, amount } : f)))
  }

  function resetToBase() {
    if (!base.data) return
    setTouched(true)
    setFees(
      items.map((it) => ({
        itemCode: it.code,
        amount: base.data!.find((f) => f.itemCode === it.code)?.amount ?? 0,
      })),
    )
  }

  return (
    <Modal
      wide
      title={value ? '수강 금액 수정' : '수강 추가'}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>취소</Button>
          {/* 저장 중에는 잠근다 — 연달아 눌러도 요청이 한 번만 간다. 서버도 지금
              값을 기준으로 차액을 셈하므로 두 번 가도 기록이 겹치지 않는다. */}
          <Button
            variant="primary"
            onClick={() => save.mutate()}
            disabled={save.isPending || (canRegister && !deltaChoiceReady(delta))}
          >
            {save.isPending ? '저장 중…' : '저장'}
          </Button>
        </>
      }
    >
      {value ? (
        <Notice tone="info">
          {value.grade}학년 {value.classNo}반 {value.studentNo}번 <b>{value.name}</b> ·{' '}
          <b>{value.deptLabel}</b>
          <div className="hint" style={{ marginTop: 4 }}>
            학생과 부서는 바꿀 수 없습니다. 부서를 옮기려면 이 수강을 취소하고 새로 등록해 주세요.
          </div>
        </Notice>
      ) : (
        <>
          <StudentPicker value={studentId} onChange={(id) => setStudentId(id)} />
          <div style={{ height: 14 }} />
          <Field label="부서" hint="현재 작업공간에 등록된 부서만 나옵니다.">
            <Select
              value={departmentId ?? ''}
              onChange={(e) => {
                setDepartmentId(e.target.value ? Number(e.target.value) : null)
                setTouched(false)
              }}
              style={{ maxWidth: 320 }}
            >
              <option value="">선택</option>
              {departments.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                  {d.className ? ` ${d.className}` : ''} — {won(d.total)}원
                </option>
              ))}
            </Select>
          </Field>
        </>
      )}

      <div style={{ height: 16 }} />
      <div className="card__head" style={{ padding: 0, border: 'none', marginBottom: 8 }}>
        <span className="card__title">금액</span>
        {base.data && (
          <div style={{ marginLeft: 'auto', display: 'flex', alignItems: 'center', gap: 8 }}>
            <span className="hint">부서 기준 {won(baseTotal)}원</span>
            <Button small onClick={resetToBase} disabled={!differs}>
              기준금액으로
            </Button>
          </div>
        )}
      </div>

      <div className="grid4">
        {items.map((it) => (
          <Field key={it.code} label={it.name}>
            <MoneyInput
              value={fees.find((f) => f.itemCode === it.code)?.amount ?? 0}
              onValue={(n) => setFee(it.code, n)}
            />
          </Field>
        ))}
      </div>

      <div
        style={{
          marginTop: 14,
          display: 'flex',
          justifyContent: 'flex-end',
          alignItems: 'baseline',
          gap: 8,
        }}
      >
        <span className="field__label">합계</span>
        <span
          style={{
            fontSize: 18,
            fontWeight: 700,
            color: 'var(--navy-800)',
            fontVariantNumeric: 'tabular-nums',
          }}
        >
          {won(total)}
        </span>
        <span className="hint">원</span>
      </div>

      {differs && (
        <div style={{ marginTop: 10 }}>
          <Notice tone="warn">
            부서 기준금액({won(baseTotal)}원)과 다릅니다. 이 학생에게만 적용되며 부서정보는
            바뀌지 않습니다.
          </Notice>
        </div>
      )}

      {canRegister && ds && (
        <DeltaChoice
          value={delta}
          onChange={setDelta}
          refund={ds.refund}
          additional={ds.additional}
        />
      )}
      {value && value.status !== 'ACTIVE' && ds?.changed && (
        <div className="hint" style={{ marginTop: 10 }}>
          취소한 수강 건의 금액을 고치면, 이미 있는 <b>취소 환불</b> 기록이 [추가징수·환불 관리]에서
          ‘확인 필요’로 뜹니다. 환불액은 거기서 정리해 주세요 — 여기서 따로 등록하면 같은 돈이 두
          번 셈됩니다.
        </div>
      )}

      <div style={{ height: 12 }} />
      <Field label="변경사유" hint="변경이력에 남습니다.">
        <Input
          value={reason}
          placeholder={value ? '교재 자체 준비 · 형제 할인 등' : '선택 입력'}
          onChange={(e) => setReason(e.target.value)}
        />
      </Field>

      {!value && (
        <AdjustmentToggle
          label="추가징수 대상"
          hint={
            <>
              이미 이 기간 수강료를 걷은 뒤에 들어온 학생이면 체크하세요. 위에 적은 금액{' '}
              <b>{won(total)}원</b>이 [수강 관리 › 추가징수·환불 관리]의 추가징수로 남습니다.
              <br />
              최초 징수 전에 넣는 학생이면 체크하지 않습니다 — 프로그램이 등록일만 보고
              스스로 정하지 않습니다.
            </>
          }
          on={addCharge}
          setOn={setAddCharge}
          occurredOn={occurredOn}
          setOccurredOn={setOccurredOn}
          note={adjNote}
          setNote={setAdjNote}
        />
      )}

      {!value && noticeAction && (
        <>
          <label
            style={{ display: 'flex', alignItems: 'center', gap: 8, marginTop: 14, cursor: 'pointer' }}
          >
            <input type="checkbox" checked={notify} onChange={(e) => setNotify(e.target.checked)} />
            <b>수강 변동 안내 대상으로 등록</b>
          </label>
          <div className="hint" style={{ marginTop: 6 }}>
            [수강 관리 › 수강 변동 안내]에 '추가'로 올라갑니다. 학기 초 명단을 처음 넣는
            중이라면 체크를 푸세요.
          </div>
        </>
      )}
    </Modal>
  )
}
