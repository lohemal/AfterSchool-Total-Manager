/**
 * 지원금 사용 대장 (v0.1.13) — 방과후 지원금 · 자유수강권.
 *
 * 학년도의 여러 작업공간에 걸쳐 학생별로 지원금을 얼마나 썼는지 모아 본다.
 * **화면에서 다시 계산하지 않는다.** 작업공간마다 최신 정산 결과를 모은 값이고,
 * Excel 도 같은 자료로 만든다.
 */

import { useMutation, useQuery } from '@tanstack/react-query'
import { useEffect, useMemo, useState } from 'react'

import { cmp, DataTable, type Column } from '@/components/DataTable'
import { BulkSettleModal } from '@/components/BulkSettleModal'
import { Modal } from '@/components/Modal'
import { RefundAdjustModal } from '@/components/RefundAdjustModal'
import { useToast } from '@/components/Toast'
import { Button, Card, Empty, Field, Notice, Search, Select } from '@/components/ui'
import { api, errorMessage } from '@/ipc/api'
import type { LedgerRow, ProgramCode } from '@/ipc/types'
import { won } from '@/lib/format'
import { saveExport } from '@/lib/saveFile'
import { useApp } from '@/lib/useApp'

export function VoucherLedgerPage() {
  return <LedgerPage program="VOUCHER" title="방과후 지원금 사용 대장" />
}

export function FreeVoucherLedgerPage() {
  return <LedgerPage program="FREE_VOUCHER" title="자유수강권 사용 대장" />
}

const dash = <span className="muted">—</span>

function LedgerPage({ program, title }: { program: ProgramCode; title: string }) {
  const app = useApp()
  const toast = useToast()
  const yearId = app.year?.id ?? null
  const [periodId, setPeriodId] = useState<number | null>(null)
  const [query, setQuery] = useState('')
  const [detail, setDetail] = useState<LedgerRow | null>(null)
  const [bulk, setBulk] = useState(false)
  const [adjusting, setAdjusting] = useState<LedgerRow | null>(null)

  // 학년도를 바꾸면 지원기간도 새 학년도의 것이어야 한다
  useEffect(() => setPeriodId(null), [yearId])

  const view = useQuery({
    queryKey: ['ledger', yearId, program, periodId],
    queryFn: () => api.ledgerView(yearId!, program, periodId),
    enabled: yearId !== null,
  })
  const l = view.data

  const rows = useMemo(() => {
    const q = query.trim()
    const out = l?.rows ?? []
    if (!q) return out
    return out.filter(
      (r) => r.name.includes(q) || `${r.grade}-${r.classNo}-${r.studentNo}`.startsWith(q),
    )
  }, [l, query])

  const summaryExport = useMutation({
    mutationFn: () =>
      saveExport(
        () => api.ledgerSummaryExport(yearId!, program, periodId),
        toast,
        (r) => `학생 ${r.rows}명`,
      ),
  })
  const detailExport = useMutation({
    mutationFn: () =>
      saveExport(
        () => api.ledgerDetailExport(yearId!, program, periodId, null),
        toast,
        (r) => `${r.rows}줄`,
      ),
  })

  if (yearId === null) {
    return (
      <div className="page">
        <div className="page__head">
          <h1 className="page__title">{title}</h1>
        </div>
        <Card>
          <Empty title="학년도가 없습니다">먼저 학년도를 만들어 주세요.</Empty>
        </Card>
      </div>
    )
  }

  const columns: Column<LedgerRow>[] = [
    { key: 'grade', head: '학년', width: 54, sort: cmp.num((r) => r.grade), render: (r) => r.grade },
    { key: 'classNo', head: '반', width: 54, sort: cmp.classNo((r) => r.classNo), render: (r) => r.classNo },
    { key: 'studentNo', head: '번호', width: 54, sort: cmp.num((r) => r.studentNo), render: (r) => r.studentNo },
    { key: 'name', head: '이름', width: 96, sort: cmp.text((r) => r.name), render: (r) => r.name },
    ...(l?.columns ?? []).map<Column<LedgerRow>>((c, i) => ({
      key: `ws-${c.workspaceId}`,
      head: c.name,
      align: 'num' as const,
      width: 96,
      sort: cmp.num((r) => r.usage[i]),
      render: (r) => (r.usage[i] ? won(r.usage[i]) : <span className="muted">0</span>),
    })),
    {
      key: 'total',
      head: '누적',
      align: 'num',
      width: 104,
      sort: cmp.num((r) => r.total),
      render: (r) => <b>{won(r.total)}</b>,
    },
    {
      key: 'limit',
      head: '한도',
      align: 'num',
      width: 104,
      render: (r) => (r.unlimited ? <span className="tag">무제한</span> : won(r.limit)),
    },
    {
      key: 'remaining',
      head: '잔액',
      align: 'num',
      width: 104,
      sort: cmp.num((r) => r.remaining ?? Number.MAX_SAFE_INTEGER),
      render: (r) =>
        r.remaining === null ? (
          dash
        ) : (
          <b style={{ color: r.remaining < 0 ? 'var(--amber-600)' : undefined }}>{won(r.remaining)}</b>
        ),
    },
  ]

  const totalSum = rows.reduce((s, r) => s + r.total, 0)
  const busy = summaryExport.isPending || detailExport.isPending

  return (
    <div className="page">
      <div className="page__head">
        <div>
          <h1 className="page__title">{title}</h1>
          <p className="page__desc">
            <b>{app.year?.name}</b> — 작업공간마다 최신 정산 결과를 모아 학생별 사용액과 잔액을 봅니다.
          </p>
        </div>
        <div className="page__actions">
          <Button disabled={busy || !l} onClick={() => summaryExport.mutate()}>
            학생별 사용 현황 Excel
          </Button>
          <Button disabled={busy || !l} onClick={() => detailExport.mutate()}>
            상세 사용내역 Excel
          </Button>
        </div>
      </div>

      {view.isError && <Notice tone="bad">대장을 불러오지 못했습니다. {errorMessage(view.error)}</Notice>}
      {l && !l.hasPolicy && (
        <Notice tone="warn">
          {l.programLabel} 지원정책이 없어 한도를 0원으로 봅니다. [학년도 지원금 설정]에서 정책을
          저장해 주세요.
        </Notice>
      )}
      {l && l.stale.length > 0 && (
        <Notice
          tone="warn"
          actions={
            <Button small variant="primary" onClick={() => setBulk(true)}>
              일괄 정산 생성
            </Button>
          }
        >
          {l.columns.length > 0 && <b>{l.stale.length}개 작업공간의 정산 데이터가 없거나 최신이 아닙니다. </b>}
          {l.columns.filter((c) => c.state === 'NONE').length > 0 && (
            <>
              정산 없음 {l.columns.filter((c) => c.state === 'NONE').length}개(
              {l.columns.filter((c) => c.state === 'NONE').map((c) => c.name).join(', ')}) ·{' '}
            </>
          )}
          {l.columns.filter((c) => c.state !== 'NONE' && c.state !== 'FRESH').length > 0 && (
            <>
              재정산 필요 {l.columns.filter((c) => c.state !== 'NONE' && c.state !== 'FRESH').length}개(
              {l.columns.filter((c) => c.state !== 'NONE' && c.state !== 'FRESH').map((c) => c.name).join(', ')}) ·{' '}
            </>
          )}
          이 작업공간의 숫자는 마지막 정산 기준이며, 정산이 없으면 0원으로 나옵니다.
        </Notice>
      )}

      <Card flush title="학생별 사용 현황">
        <div style={{ padding: 12 }}>
          <div className="toolbar">
            <Field label="지원기간">
              <Select
                value={periodId ?? ''}
                onChange={(e) => setPeriodId(e.target.value === '' ? null : Number(e.target.value))}
                style={{ width: 200 }}
              >
                <option value="">학년도 전체</option>
                {(l?.periods ?? []).map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.startDate} ~ {p.endDate})
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="검색">
              <Search value={query} onValue={setQuery} placeholder="이름 또는 3-1-5" />
            </Field>
            <Button onClick={() => setQuery('')}>초기화</Button>
            <span className="toolbar__spacer" />
            <span className="hint">
              {periodId === null
                ? '한도는 연간 한도입니다.'
                : l?.carryover
                  ? '한도는 이 기간 한도에 앞선 기간의 남은 금액(이월)을 더한 값입니다. 연간 한도를 넘지 않습니다.'
                  : '한도는 이 기간 한도입니다. 연간 한도를 넘지 않습니다.'}
            </span>
          </div>
        </div>

        <DataTable
          rows={rows}
          columns={columns}
          getId={(r) => r.studentId}
          onRowClick={(r) => setDetail(r)}
          empty={
            view.isLoading
              ? '불러오는 중…'
              : (l?.columns.length ?? 0) === 0
                ? '이 기간에 속한 작업공간이 없습니다.'
                : '대상 학생이 없습니다.'
          }
          foot={
            <>
              <span>
                모두 <b>{rows.length}</b>명 — 줄을 누르면 작업공간별 흐름과 부서별 상세가 열립니다
              </span>
              <span className="toolbar__spacer" />
              <span>
                누적 합계 <b style={{ color: 'var(--navy-800)' }}>{won(totalSum)}</b>
              </span>
            </>
          }
        />
      </Card>

      {detail && (
        <LedgerStudentModal
          yearId={yearId}
          program={program}
          periodId={periodId}
          row={detail}
          onClose={() => setDetail(null)}
          onAdjust={() => {
            setAdjusting(detail)
            setDetail(null)
          }}
        />
      )}

      {adjusting && l && l.columns.length > 0 && (
        <RefundAdjustModal
          studentId={adjusting.studentId}
          studentLabel={`${adjusting.grade}학년 ${adjusting.classNo}반 ${adjusting.studentNo}번 ${adjusting.name}`}
          workspaces={l.columns.map((c) => ({ id: c.workspaceId, name: c.name }))}
          defaultWorkspaceId={
            // 지금 고른 작업공간이 이 기간에 있으면 그것, 아니면 기간의 마지막 작업공간
            l.columns.find((c) => c.workspaceId === app.workspaceId)?.workspaceId ??
            l.columns[l.columns.length - 1].workspaceId
          }
          onClose={() => setAdjusting(null)}
        />
      )}

      {bulk && l && (
        <BulkSettleModal
          yearId={yearId!}
          workspaceIds={l.columns.map((c) => c.workspaceId)}
          scopeLabel={`${app.year?.name ?? ''} ${l.periodName || '학년도 전체'}`}
          onClose={() => setBulk(false)}
          onDone={() => void view.refetch()}
        />
      )}
    </div>
  )
}

function LedgerStudentModal({
  yearId,
  program,
  periodId,
  row,
  onClose,
  onAdjust,
}: {
  yearId: number
  program: ProgramCode
  periodId: number | null
  row: LedgerRow
  onClose: () => void
  onAdjust: () => void
}) {
  const toast = useToast()
  const q = useQuery({
    queryKey: ['ledger-student', yearId, program, periodId, row.studentId],
    queryFn: () => api.ledgerStudent(yearId, program, periodId, row.studentId),
  })
  const d = q.data
  const download = useMutation({
    mutationFn: () =>
      saveExport(() => api.ledgerDetailExport(yearId, program, periodId, row.studentId), toast, (r) => `${r.rows}줄`),
  })

  return (
    <Modal
      wide
      title={`${row.grade}학년 ${row.classNo}반 ${row.studentNo}번 ${row.name}`}
      onClose={onClose}
      footer={
        <>
          <span className="hint" style={{ marginRight: 'auto' }}>
            한도 {row.unlimited ? '무제한' : `${won(row.limit)}원`} · 누적 {won(row.total)}원
          </span>
          <Button onClick={onAdjust} title="수강을 취소하지 않고 환불하고, 재원(수익자 · 이용권 · 자유수강권)을 정합니다">
            환불·조정
          </Button>
          <Button disabled={download.isPending} onClick={() => download.mutate()}>
            이 학생 상세내역 Excel
          </Button>
          <Button onClick={onClose}>닫기</Button>
        </>
      }
    >
      {q.isLoading && <div className="hint">불러오는 중…</div>}
      {q.isError && <Notice tone="bad">{errorMessage(q.error)}</Notice>}
      {d && (
        <>
          <div className="tableWrap" style={{ border: '1px solid var(--gray-200)', marginBottom: 12 }}>
            <table className="table">
              <thead>
                <tr>
                  <th className="left">작업공간</th>
                  <th className="num" style={{ width: 110 }}>이전 누적</th>
                  <th className="num" style={{ width: 110 }}>이번 사용</th>
                  <th className="num" style={{ width: 110 }}>누적</th>
                  <th className="num" style={{ width: 110 }}>잔액</th>
                </tr>
              </thead>
              <tbody>
                {d.flows.map((f) => (
                  <tr key={f.workspaceId}>
                    <td className="left">{f.workspaceName}</td>
                    <td className="num">{won(f.before)}</td>
                    <td className="num">{won(f.used)}</td>
                    <td className="num">
                      <b>{won(f.cumulative)}</b>
                    </td>
                    <td className="num">{f.remaining === null ? dash : won(f.remaining)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="tableWrap" style={{ border: '1px solid var(--gray-200)', maxHeight: 320 }}>
            <table className="table">
              <thead>
                <tr>
                  <th className="left" style={{ width: 120 }}>작업공간</th>
                  <th className="left">부서</th>
                  <th className="left" style={{ width: 90 }}>항목</th>
                  <th className="num" style={{ width: 110 }}>사용금액</th>
                </tr>
              </thead>
              <tbody>
                {d.lines.length === 0 && (
                  <tr>
                    <td colSpan={4} className="muted">
                      사용 내역이 없습니다.
                    </td>
                  </tr>
                )}
                {d.lines.map((x, i) => (
                  <tr key={i}>
                    <td className="left">{x.workspaceName}</td>
                    <td className="left">{x.deptLabel}</td>
                    <td className="left">{x.itemName}</td>
                    <td className="num">{won(x.amount)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </Modal>
  )
}
