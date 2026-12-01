/**
 * 환불·조정 (v0.1.13) — 수강을 취소하지 않고 돈을 돌려주는 일(휴강 · 수업일수 감소 ·
 * 재료비 반환 등).
 *
 * [방과후 이용권] · [지원금 사용 대장] 두 화면이 이 창 하나를 쓴다. 저장은 서버의
 * `refund_adjust_create` 하나로 간다 — 기존 '개별 조정' 환불 기록을 만들고(금액이 줄고
 * 수강은 수강중 그대로) 그 기록에 재원별 환불액을 붙인다. 그래서 [추가·취소 관리]에서
 * 같은 기록으로 보이고, 지우면 금액과 재원 지정이 함께 되돌아간다.
 *
 * 합계 숫자를 직접 고치지 않는다. 반드시 **작업공간 → 부서 → 항목**의 실제 수강 건에
 * 묶인 환불이다.
 */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { api, errorMessage } from '@/ipc/api'
import { won } from '@/lib/format'
import { defaultSplit, splitProblem } from '@/lib/refundFund'

import { todayISO } from './AdjustmentToggle'
import { Modal } from './Modal'
import { useToast } from './Toast'
import { Button, Empty, Field, Input, MoneyInput, Notice, Select } from './ui'

export interface AdjustWorkspace {
  id: number
  name: string
}

type Cell = { refund: number; voucher: number; freeVoucher: number; touched: boolean }

export function RefundAdjustModal({
  studentId,
  studentLabel,
  workspaces,
  defaultWorkspaceId,
  onClose,
  onDone,
}: {
  studentId: number
  studentLabel: string
  /** 고를 수 있는 작업공간 (하나면 고르는 칸을 숨긴다) */
  workspaces: AdjustWorkspace[]
  defaultWorkspaceId: number
  onClose: () => void
  onDone?: () => void
}) {
  const qc = useQueryClient()
  const toast = useToast()
  const [wsId, setWsId] = useState(defaultWorkspaceId)
  const [enrollmentId, setEnrollmentId] = useState<number | null>(null)
  const [cells, setCells] = useState<Record<string, Cell>>({})
  const [occurredOn, setOccurredOn] = useState(todayISO())
  const [note, setNote] = useState('')

  const targets = useQuery({
    queryKey: ['refund-adjust-targets', wsId, studentId],
    queryFn: () => api.refundAdjustTargets(wsId, studentId),
  })
  const list = targets.data ?? []
  const target = list.find((t) => t.enrollmentId === enrollmentId) ?? (list.length === 1 ? list[0] : undefined)

  const rows = (target?.items ?? []).map((it) => {
    const c = cells[it.itemCode] ?? { refund: 0, voucher: 0, freeVoucher: 0, touched: false }
    const base = { refund: c.refund, preSelfPay: it.selfPay, preVoucher: it.voucher, preFreeVoucher: it.freeVoucher }
    // 재원 칸을 손대기 전에는 수익자 우선 기본값을 따라간다
    const split = c.touched ? { voucher: c.voucher, freeVoucher: c.freeVoucher } : defaultSplit(base)
    const problem =
      c.refund > it.charge
        ? `지금 금액 ${won(it.charge)}원보다 많이 환불할 수 없습니다.`
        : splitProblem(base, split.voucher, split.freeVoucher)
    return { it, refund: c.refund, ...split, self: c.refund - split.voucher - split.freeVoucher, problem }
  })
  const set = (code: string, patch: Partial<Cell>) =>
    setCells((m) => {
      const cur = m[code] ?? { refund: 0, voucher: 0, freeVoucher: 0, touched: false }
      const row = rows.find((r) => r.it.itemCode === code)
      // 재원 칸을 처음 손댈 때 지금 보이는 기본값에서 시작한다
      const seeded = !cur.touched && patch.touched && row ? { voucher: row.voucher, freeVoucher: row.freeVoucher } : {}
      return { ...m, [code]: { ...cur, ...seeded, ...patch } }
    })
  const sum = (f: (r: (typeof rows)[number]) => number) => rows.reduce((s, r) => s + f(r), 0)
  const total = sum((r) => r.refund)
  const bad = rows.some((r) => r.refund > 0 && r.problem)
  const ready = !!target && total > 0 && !bad && note.trim() !== '' && occurredOn.trim() !== ''

  const save = useMutation({
    mutationFn: () =>
      api.refundAdjustCreate({
        enrollmentId: target!.enrollmentId,
        refunds: rows.filter((r) => r.refund > 0).map((r) => ({ itemCode: r.it.itemCode, amount: r.refund })),
        occurredOn,
        note: note.trim(),
        funds: rows
          .filter((r) => r.refund > 0)
          .map((r) => ({ itemCode: r.it.itemCode, voucher: r.voucher, freeVoucher: r.freeVoucher })),
      }),
    onSuccess: () => {
      toast.ok(`환불 ${won(total)}원을 등록했습니다. 이 작업공간을 다시 정산하면 반영됩니다.`)
      void qc.invalidateQueries()
      onDone?.()
      onClose()
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  const resetPick = () => {
    setEnrollmentId(null)
    setCells({})
  }

  return (
    <Modal
      wide
      title={`환불·조정 — ${studentLabel}`}
      onClose={onClose}
      footer={
        <>
          <span className="hint" style={{ marginRight: 'auto' }}>
            총 환불 <b>{won(total)}</b>원 · 수익자 {won(sum((r) => r.self))} · 이용권 {won(sum((r) => r.voucher))} ·
            자유수강권 {won(sum((r) => r.freeVoucher))}
          </span>
          <Button onClick={onClose}>취소</Button>
          <Button variant="primary" disabled={!ready || save.isPending} onClick={() => save.mutate()}>
            {save.isPending ? '저장 중…' : '저장'}
          </Button>
        </>
      }
    >
      <div className="grid3">
        <Field label="작업공간">
          <Select
            value={wsId}
            disabled={workspaces.length <= 1}
            onChange={(e) => {
              setWsId(Number(e.target.value))
              resetPick()
            }}
          >
            {workspaces.map((w) => (
              <option key={w.id} value={w.id}>
                {w.name}
              </option>
            ))}
          </Select>
        </Field>
        <Field label="부서">
          <Select
            value={target?.enrollmentId ?? ''}
            onChange={(e) => {
              resetPick()
              setEnrollmentId(Number(e.target.value) || null)
            }}
          >
            {list.length !== 1 && <option value="">부서를 고르세요</option>}
            {list.map((t) => (
              <option key={t.enrollmentId} value={t.enrollmentId}>
                {t.deptLabel}
              </option>
            ))}
          </Select>
        </Field>
        <Field label="발생일">
          <Input type="date" value={occurredOn} onChange={(e) => setOccurredOn(e.target.value)} />
        </Field>
      </div>
      <div style={{ height: 8 }} />
      <Field label="사유">
        <Input value={note} placeholder="예) 휴강, 수업일수 감소, 재료비 반환" onChange={(e) => setNote(e.target.value)} />
      </Field>
      <div style={{ height: 12 }} />

      {targets.isError && <Notice tone="bad">{errorMessage(targets.error)}</Notice>}
      {targets.isSuccess && list.length === 0 && (
        <Empty title="수강중인 부서가 없습니다">
          이 작업공간에서 이 학생이 수강중인 부서가 없습니다. 취소한 수강의 환불은 [추가·취소 관리]에서
          재원을 지정하세요.
        </Empty>
      )}

      {target && (
        <div className="tableWrap">
          <table className="table">
            <thead>
              <tr>
                <th style={{ width: 80 }}>항목</th>
                <th className="num">지금 금액</th>
                <th className="num">환불액</th>
                <th className="num">수익자 부담금</th>
                <th className="num">방과후 이용권</th>
                <th className="num">자유수강권</th>
                <th className="left">확인</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.it.itemCode}>
                  <td>{r.it.itemName}</td>
                  <td className="num">{won(r.it.charge)}</td>
                  <td className="num">
                    <MoneyInput
                      value={r.refund}
                      disabled={r.it.charge === 0}
                      onValue={(n) => set(r.it.itemCode, { refund: n })}
                      style={{ width: 96 }}
                    />
                  </td>
                  <td className="num">
                    {won(r.self)}
                    <div className="hint">지금 {won(r.it.selfPay)}</div>
                  </td>
                  <td className="num">
                    <MoneyInput
                      value={r.voucher}
                      disabled={r.refund === 0 || (r.it.voucher === 0 && r.voucher === 0)}
                      onValue={(n) => set(r.it.itemCode, { voucher: n, touched: true })}
                      style={{ width: 96 }}
                    />
                    <div className="hint">지금 {won(r.it.voucher)}</div>
                  </td>
                  <td className="num">
                    <MoneyInput
                      value={r.freeVoucher}
                      disabled={r.refund === 0 || (r.it.freeVoucher === 0 && r.freeVoucher === 0)}
                      onValue={(n) => set(r.it.itemCode, { freeVoucher: n, touched: true })}
                      style={{ width: 96 }}
                    />
                    <div className="hint">지금 {won(r.it.freeVoucher)}</div>
                  </td>
                  <td className="left">
                    {r.refund === 0 ? (
                      <span className="muted">—</span>
                    ) : r.problem ? (
                      <span style={{ color: 'var(--red-600)' }}>{r.problem}</span>
                    ) : (
                      <span className="muted">✓</span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <div className="hint" style={{ marginTop: 10, lineHeight: 1.8 }}>
        수강을 취소하지 않고 돌려주는 돈입니다. 저장하면 학생 금액이 환불액만큼 줄고(수강중 그대로)
        [추가·취소 관리]에 환불 기록이 생깁니다. 재원은 기본이 <b>수익자 우선</b>이며, 방과후드림 환불
        결과에 맞춰 이용권 · 자유수강권 환불액을 고치세요.
        <br />
        이 작업공간 정산은 <b>재정산 필요</b>가 됩니다. 다시 정산하면 재원별 배분과 지원금 사용 대장에
        반영됩니다. 기록을 지우면 금액과 재원 지정이 함께 되돌아갑니다.
      </div>
    </Modal>
  )
}
