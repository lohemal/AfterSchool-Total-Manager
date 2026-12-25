/**
 * 수강료 일괄 계산 (v0.1.15).
 *
 * 1) 미리보기 — 서버가 지금 기간 · 휴업일로 모든 부서를 셈한다. 아무것도 쓰지 않는다.
 * 2) 고른 부서의 **기준금액**만 바꾼다. 본 금액을 함께 보내, 그 사이 일정이 바뀌었으면
 *    서버가 거절한다.
 * 3) 수강중인 학생에게도 반영할지는 따로 고른다 — 기존 [부서금액 반영] 창을 쓴다.
 */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Fragment, useEffect, useState } from 'react'

import { api, errorMessage } from '@/ipc/api'
import type { DeptCalc } from '@/ipc/types'
import { applicable, signed } from '@/lib/feeRule'
import { won } from '@/lib/format'
import { ClosureModal } from '@/pages/CustomFeePage'

import { Modal } from './Modal'
import { useToast } from './Toast'
import { Button, Empty, Notice } from './ui'

export function FeeCalcModal({
  workspaceId,
  onClose,
  onApplied,
}: {
  workspaceId: number
  onClose: () => void
  /** 기준금액이 바뀐 부서들. `students` 면 학생 금액 반영으로 이어 간다 */
  onApplied: (departmentIds: number[], students: boolean) => void
}) {
  const qc = useQueryClient()
  const toast = useToast()
  const [picked, setPicked] = useState<number[]>([])
  const [open, setOpen] = useState<number | null>(null)
  const [closures, setClosures] = useState(false)

  const rep = useQuery({
    queryKey: ['fee-calc', workspaceId],
    queryFn: () => api.feeCalcPreview(workspaceId),
    staleTime: 0,
  })
  const r = rep.data
  const rows = (r?.rows ?? []).filter((x) => x.hasRule)
  const manual = (r?.rows ?? []).filter((x) => !x.hasRule)
  const ready = rows.filter(applicable)
  const changed = ready.filter((x) => x.changed)

  // 새로 셈할 때마다 '바뀐 부서'를 고른 채로 시작한다
  useEffect(() => {
    if (r) setPicked(r.rows.filter((x) => applicable(x) && x.changed).map((x) => x.departmentId))
  }, [r])

  const targets = changed.filter((x) => picked.includes(x.departmentId))
  const students = targets.reduce((s, x) => s + x.enrollmentCount, 0)

  const apply = useMutation({
    mutationFn: async (toStudents: boolean) => {
      const res = await api.feeCalcApply(
        workspaceId,
        targets.map((x) => ({
          departmentId: x.departmentId,
          expected: x.items
            .filter((i) => i.calculated !== null)
            .map((i) => ({ itemCode: i.itemCode, amount: i.calculated! })),
        })),
      )
      return { ids: res.departmentIds, toStudents }
    },
    onSuccess: ({ ids, toStudents }) => {
      toast.ok(`${ids.length}개 부서의 기준금액을 계산 결과로 바꿨습니다.`)
      onApplied(ids, toStudents)
    },
    onError: (e) => {
      toast.bad(errorMessage(e))
      void rep.refetch()
    },
  })

  const toggle = (id: number) =>
    setPicked((p) => (p.includes(id) ? p.filter((x) => x !== id) : [...p, id]))

  return (
    <Modal
      wide
      title="수강료 일괄 계산"
      onClose={onClose}
      footer={
        <>
          <span className="hint" style={{ marginRight: 'auto' }}>
            반영 대상 <b>{targets.length}개</b> 부서 · 수강중 {students}건
          </span>
          <Button onClick={onClose}>취소</Button>
          <Button
            disabled={targets.length === 0 || apply.isPending}
            onClick={() => apply.mutate(false)}
            title="수강중인 학생의 금액은 그대로 두고 부서 기준금액만 바꿉니다"
          >
            기준금액만 반영
          </Button>
          <Button
            variant="primary"
            disabled={targets.length === 0 || students === 0 || apply.isPending}
            onClick={() => apply.mutate(true)}
            title="기준금액을 바꾼 뒤, 학생별로 무엇이 바뀌는지 확인하는 창으로 이어집니다"
          >
            반영하고 수강생 금액 확인
          </Button>
        </>
      }
    >
      {rep.isError && <Notice tone="bad">{errorMessage(rep.error)}</Notice>}
      {r && (
        <div className="toolbar" style={{ marginBottom: 10 }}>
          <span>
            <b>{r.workspaceName}</b>{' '}
            <span className="muted">
              {r.startDate} ~ {r.endDate}
            </span>
          </span>
          <Button small onClick={() => setClosures(true)}>
            휴업일 관리 ({r.closures.length})
          </Button>
          <span className="toolbar__spacer" />
          <Button small onClick={() => setPicked(changed.map((x) => x.departmentId))}>
            변경된 부서 모두 선택
          </Button>
          <Button small onClick={() => setPicked([])}>
            선택 해제
          </Button>
        </div>
      )}

      {r && rows.length === 0 && (
        <Empty title="자동 계산을 쓰는 부서가 없습니다">
          부서를 두 번 눌러 [기준 수강료]에서 항목의 계산 방식을 자동으로 바꾸거나, [이전 작업공간
          설정 가져오기]를 쓰세요.
        </Empty>
      )}

      {rows.length > 0 && (
        <div className="tableWrap" style={{ maxHeight: 380 }}>
          <table className="table">
            <thead>
              <tr>
                <th className="check" />
                <th className="left">부서</th>
                <th className="num">횟수</th>
                <th className="num">차시</th>
                <th className="num">기존 합계</th>
                <th className="num">계산 후</th>
                <th className="num">증감</th>
                <th className="left">상태</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((x) => (
                <Fragment key={x.departmentId}>
                  <tr>
                    <td className="check">
                      <input
                        type="checkbox"
                        aria-label={`${x.deptLabel} 반영`}
                        disabled={!applicable(x) || !x.changed}
                        checked={picked.includes(x.departmentId)}
                        onChange={() => toggle(x.departmentId)}
                      />
                    </td>
                    <td className="left">
                      <button
                        type="button"
                        className="linkBtn"
                        aria-expanded={open === x.departmentId}
                        onClick={() => setOpen(open === x.departmentId ? null : x.departmentId)}
                      >
                        {open === x.departmentId ? '▾' : '▸'} {x.deptLabel}
                      </button>
                    </td>
                    <td className="num">{x.classes}</td>
                    <td className="num">{x.sessions}</td>
                    <td className="num">{won(x.currentTotal)}</td>
                    <td className="num">{x.problem ? '—' : <b>{won(x.newTotal)}</b>}</td>
                    <td className="num">{x.problem ? '—' : signed(x.newTotal - x.currentTotal)}</td>
                    <td className="left">
                      {x.problem ? (
                        <span style={{ color: 'var(--red-600)' }}>건너뜀 — {x.problem}</span>
                      ) : x.changed ? (
                        <span className="tag tag--warn">변경</span>
                      ) : (
                        <span className="muted">그대로</span>
                      )}
                    </td>
                  </tr>
                  {open === x.departmentId && (
                    <tr>
                      <td />
                      <td colSpan={7} className="left">
                        <Detail row={x} />
                      </td>
                    </tr>
                  )}
                </Fragment>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {manual.length > 0 && (
        <div className="hint" style={{ marginTop: 10 }}>
          자동 계산 설정이 없어 건너뛴 부서 {manual.length}개: {manual.map((x) => x.deptLabel).join(', ')}
        </div>
      )}
      <div className="hint" style={{ marginTop: 8, lineHeight: 1.8 }}>
        반영하기 전에는 아무 금액도 바뀌지 않습니다. 수기 입력 항목은 그대로 둡니다. 기준금액이
        바뀌면 이 작업공간 정산은 <b>재정산 필요</b>가 됩니다.
      </div>

      {closures && r && (
        <ClosureModal
          workspaceId={workspaceId}
          report={r}
          onClose={() => setClosures(false)}
          onChanged={() => void qc.invalidateQueries({ queryKey: ['fee-calc'] })}
        />
      )}
    </Modal>
  )
}

function Detail({ row }: { row: DeptCalc }) {
  const off = row.sessionList.filter((s) => s.sessions === 0)
  return (
    <div style={{ padding: '4px 0 8px', lineHeight: 1.9 }}>
      {row.items.map((i) => (
        <div key={i.itemCode}>
          <b>{i.itemName}</b>{' '}
          {i.auto ? (
            i.calculated !== null ? (
              <>
                {won(i.current)} → <b>{won(i.calculated)}</b> ({signed(i.calculated - i.current)}){' '}
                <span className="muted">{i.formula}</span>
              </>
            ) : (
              <span className="muted">계산하지 못함</span>
            )
          ) : (
            <>
              {won(i.current)} <span className="muted">수기 입력 · 그대로</span>
            </>
          )}
        </div>
      ))}
      <div className="hint">
        수업일 {row.sessionList.filter((s) => s.sessions > 0).map((s) => `${s.date.slice(5)}(${s.weekday}) ${s.sessions}`).join(', ') || '없음'}
        {off.length > 0 && ` · 쉬는 날 ${off.map((s) => `${s.date.slice(5)}${s.reason ? ` ${s.reason}` : ''}`).join(', ')}`}
      </div>
    </div>
  )
}
