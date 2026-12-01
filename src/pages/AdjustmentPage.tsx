/**
 * 수강 관리 › 추가·취소 관리 (v0.1.5, 설계안 26장).
 *
 * **수강생 명단과 다른 자료다.** 수강생 명단은 *지금 이 학생이 얼마를 내는가*를
 * 다루고, 여기는 *이미 한 번 걷은 뒤에 얼마를 더 걷거나 돌려주어야 하는가*를
 * 다룬다.
 *
 * 그래서 금액이 만든 시점에서 굳는다. 나중에 수강생 명단에서 금액을 고쳐도 이
 * 기록이 저절로 따라 바뀌지 않고, **사람에게 확인을 구한다** — 이미 그 금액으로
 * 학부모에게 안내했을 수 있기 때문이다.
 *
 * 목록은 학생별 징수 내역과 같은 모양이다 — 학생당 한 줄, 누르면 부서별 상세.
 * 추가징수와 환불은 **섞지 않고 탭으로 가른다.**
 */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useMemo, useState } from 'react'

import { todayISO } from '@/components/AdjustmentToggle'
import { cmp, DataTable, type Column } from '@/components/DataTable'
import { Confirm, Modal } from '@/components/Modal'
import { useToast } from '@/components/Toast'
import { Button, Card, Empty, Field, Input, MoneyInput, Notice, Search, Select } from '@/components/ui'
import { api, errorMessage } from '@/ipc/api'
import type {
  Adjustment,
  AdjustmentDiff,
  AdjustmentFilter,
  AdjustmentReport,
  AdjustmentSource,
  BillingBatch,
  RefundFundItem,
  StudentSumRow,
} from '@/ipc/types'
import { batchRevertSentence, revertSentence, revertShift, SOURCE_TEXT } from '@/lib/delta'
import { compareClassNo, studentLabel, won } from '@/lib/format'
import { saveExport } from '@/lib/saveFile'
import { useApp } from '@/lib/useApp'

type Tab = 'ADDITIONAL' | 'REFUND'

/** 사람이 읽을 조건 문구. 파일 이름에 들어간다. */
export function condText(f: {
  from: string
  to: string
  grade: string
  classNo: string
  deptLabel: string
  query: string
}): string {
  const parts: string[] = []
  if (f.from || f.to) parts.push(`${f.from || '처음'}~${f.to || '끝'}`)
  if (f.grade) parts.push(`${f.grade}학년`)
  if (f.classNo) parts.push(`${f.classNo}반`)
  if (f.deptLabel) parts.push(`${f.deptLabel} 대상`)
  if (f.query.trim()) parts.push(`"${f.query.trim()}"`)
  return parts.join('·')
}

export function AdjustmentPage() {
  const app = useApp()
  const qc = useQueryClient()
  const toast = useToast()
  const items = app.boot.costItems
  const wsId = app.workspaceId

  const [tab, setTab] = useState<Tab>('ADDITIONAL')
  const [from, setFrom] = useState('')
  const [to, setTo] = useState('')
  const [grade, setGrade] = useState('')
  const [classNo, setClassNo] = useState('')
  const [departmentId, setDepartmentId] = useState('')
  const [query, setQuery] = useState('')
  // 발생 유형 (v0.1.9) — 취소에서 온 것, 부서 일괄, 개별 조정을 한 명단에서 가려 본다.
  const [source, setSource] = useState<AdjustmentSource | ''>('')

  const [detail, setDetail] = useState<StudentSumRow | null>(null)
  const [showDiffs, setShowDiffs] = useState(false)
  const [removing, setRemoving] = useState<Adjustment | null>(null)
  const [showBatches, setShowBatches] = useState(false)

  const filter: AdjustmentFilter = useMemo(
    () => ({
      from: from || null,
      to: to || null,
      grade: grade ? Number(grade) : null,
      classNo: classNo || null,
      departmentId: departmentId ? Number(departmentId) : null,
      query: query.trim() || null,
      source: source || null,
    }),
    [from, to, grade, classNo, departmentId, query, source],
  )

  const view = useQuery({
    queryKey: ['adjustments', wsId, filter],
    queryFn: () => api.adjustmentView(wsId!, filter),
    enabled: wsId !== null,
  })
  const all = useQuery({
    queryKey: ['adjustments-all', wsId],
    queryFn: () => api.adjustmentView(wsId!, {}),
    enabled: wsId !== null,
  })
  const departments = useQuery({
    queryKey: ['departments', wsId, ''],
    queryFn: () => api.departmentList(wsId!),
    enabled: wsId !== null,
  })

  // 필터 후보는 전체에서 뽑는다 — 거른 뒤에 뽑으면 후보가 사라진다.
  const allRows = useMemo(
    () => [...(all.data?.additional.rows ?? []), ...(all.data?.refund.rows ?? [])],
    [all.data],
  )
  const grades = useMemo(
    () => [...new Set(allRows.map((r) => r.grade))].sort((a, b) => a - b),
    [allRows],
  )
  const classes = useMemo(() => {
    const rows = allRows.filter((r) => !grade || r.grade === Number(grade))
    return [...new Set(rows.map((r) => r.classNo))].sort(compareClassNo)
  }, [allRows, grade])

  const dept = departments.data?.find((d) => d.id === Number(departmentId))
  const deptLabel = dept ? dept.name + dept.className : ''
  const cond = condText({ from, to, grade, classNo, deptLabel, query })

  const report: AdjustmentReport | undefined =
    tab === 'ADDITIONAL' ? view.data?.additional : view.data?.refund
  const 이름 = tab === 'ADDITIONAL' ? '추가징수' : '환불'

  const pending = (view.data?.additional.needsCheck ?? 0) + (view.data?.refund.needsCheck ?? 0)
  const pendingAll = view.data?.needsCheckAll ?? 0

  const download = useMutation({
    mutationFn: () =>
      saveExport(
        () => api.adjustmentExport(wsId!, filter, cond),
        toast,
        (r) => `학생 ${r.rows}줄`,
      ),
  })

  const remove = useMutation({
    mutationFn: (id: number) => api.adjustmentDelete([id]),
    onSuccess: () => {
      const reverts = removing?.source === 'DEPT_BATCH' || removing?.source === 'INDIVIDUAL'
      toast.ok(reverts ? '기록을 지우고 학생 금액을 되돌렸습니다.' : '기록을 지웠습니다.')
      setRemoving(null)
      setDetail(null)
      void qc.invalidateQueries()
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  function reset() {
    setFrom('')
    setTo('')
    setGrade('')
    setClassNo('')
    setDepartmentId('')
    setQuery('')
    setSource('')
  }

  if (wsId === null) {
    return (
      <div className="page">
        <div className="page__head">
          <h1 className="page__title">추가·취소 관리</h1>
        </div>
        <Card>
          <Empty title="작업공간이 없습니다">
            추가징수·환불은 작업공간에 속합니다. [작업공간]에서 먼저 하나 만들어 주세요.
          </Empty>
        </Card>
      </div>
    )
  }

  const rows = report?.rows ?? []
  const details = report?.details ?? []
  const feeOf = (fees: { itemCode: string; amount: number }[], code: string) =>
    fees.find((f) => f.itemCode === code)?.amount ?? 0

  const columns: Column<StudentSumRow>[] = [
    { key: 'grade', head: '학년', width: 54, sort: cmp.num((r) => r.grade), render: (r) => r.grade },
    {
      key: 'classNo',
      head: '반',
      width: 60,
      sort: cmp.classNo((r) => r.classNo),
      render: (r) => r.classNo,
    },
    {
      key: 'studentNo',
      head: '번호',
      width: 54,
      sort: cmp.num((r) => r.studentNo),
      render: (r) => r.studentNo,
    },
    { key: 'name', head: '이름', width: 104, sort: cmp.text((r) => r.name), render: (r) => r.name },
    ...items.map<Column<StudentSumRow>>((it) => ({
      key: it.code,
      head: it.name,
      align: 'num' as const,
      width: 96,
      sort: cmp.num((r) => feeOf(r.fees, it.code)),
      render: (r) => won(feeOf(r.fees, it.code)),
    })),
    {
      key: 'total',
      head: '합계',
      align: 'num',
      width: 110,
      sort: cmp.num((r) => r.total),
      render: (r) => <b>{won(r.total)}</b>,
    },
  ]

  return (
    <div className="page">
      <div className="page__head">
        <div>
          <h1 className="page__title">추가·취소 관리</h1>
          <p className="page__desc">
            <b>{app.workspace?.name}</b> — 이미 한 번 걷은 뒤에 생긴 <b>추가징수</b>와{' '}
            <b>환불</b>입니다. 수강생 명단의 현재 금액과는 다른 자료입니다.
          </p>
        </div>
        <div className="page__actions">
          <Button onClick={() => setShowBatches(true)} title="부서 일괄로 등록한 묶음을 보고 통째로 지웁니다">
            일괄 조정
          </Button>
          <Button
            variant="primary"
            onClick={() => download.mutate()}
            disabled={download.isPending || pending > 0}
            title={
              pending > 0
                ? '금액 변경 확인이 끝나야 만들 수 있습니다'
                : '추가징수·환불·상세 세 장을 한 파일로 받습니다'
            }
          >
            {download.isPending ? '만드는 중…' : 'Excel 받기'}
          </Button>
        </div>
      </div>

      {pendingAll > 0 && (
        <Notice
          tone="warn"
          actions={
            <Button small onClick={() => setShowDiffs(true)}>
              변경내역 확인
            </Button>
          }
        >
          수강생 명단에서 금액이 변경된 내역이 <b>{pendingAll}건</b> 있습니다. 추가징수·환불
          금액을 확인해 주세요.
          <div className="hint" style={{ marginTop: 4 }}>
            프로그램이 저절로 바꾸지 않습니다. 이미 그 금액으로 안내하셨다면 [기존 금액
            유지]를, 지금 금액이 맞다면 [현재 금액 반영]을 고르시면 됩니다.
          </div>
        </Notice>
      )}

      <Notice tone="info">
        여기 금액은 <b>만든 시점에서 굳습니다.</b> 추가징수는 학생을 넣을 때 확정한 금액,
        환불은 <b>취소 직전 금액 − 취소 후 최종 징수금액</b>입니다. 대상 등록은 수강생
        명단에서 학생을 추가하거나 취소할 때 체크하면 됩니다.
      </Notice>

      <div style={{ display: 'flex', gap: 6, marginBottom: 12 }}>
        {(
          [
            ['ADDITIONAL', '추가징수', view.data?.additional],
            ['REFUND', '환불', view.data?.refund],
          ] as [Tab, string, AdjustmentReport | undefined][]
        ).map(([code, label, r]) => (
          <Button
            key={code}
            variant={tab === code ? 'primary' : 'default'}
            onClick={() => {
              setTab(code)
              setDetail(null)
            }}
          >
            {label}
            {r && r.count > 0 && <span style={{ marginLeft: 6 }}>{r.students}명</span>}
            {r && r.needsCheck > 0 && (
              <span className="tag tag--warn" style={{ marginLeft: 6, padding: '0 6px' }}>
                ● {r.needsCheck}
              </span>
            )}
          </Button>
        ))}
      </div>

      <Card flush title={`${이름} 명단`}>
        <div className="toolbar">
          <Field label="발생일 시작">
            <Input type="date" value={from} onChange={(e) => setFrom(e.target.value)} style={{ width: 150 }} />
          </Field>
          <Field label="발생일 끝">
            <Input type="date" value={to} onChange={(e) => setTo(e.target.value)} style={{ width: 150 }} />
          </Field>
          <Field label="학년">
            <Select
              value={grade}
              onChange={(e) => {
                setGrade(e.target.value)
                setClassNo('')
              }}
              style={{ width: 92 }}
            >
              <option value="">전체</option>
              {grades.map((g) => (
                <option key={g} value={g}>
                  {g}학년
                </option>
              ))}
            </Select>
          </Field>
          <Field label="반">
            <Select value={classNo} onChange={(e) => setClassNo(e.target.value)} style={{ width: 92 }}>
              <option value="">전체</option>
              {classes.map((c) => (
                <option key={c} value={c}>
                  {c}반
                </option>
              ))}
            </Select>
          </Field>
          <Field label="부서 대상">
            <Select
              value={departmentId}
              onChange={(e) => setDepartmentId(e.target.value)}
              style={{ width: 160 }}
            >
              <option value="">전체</option>
              {(departments.data ?? []).map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                  {d.className ? ' ' + d.className : ''}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="학생 이름">
            <Search value={query} onValue={setQuery} placeholder="이름 일부" />
          </Field>
          <Field label="발생 유형">
            <Select
              value={source}
              onChange={(e) => setSource(e.target.value as AdjustmentSource | '')}
              style={{ width: 120 }}
            >
              <option value="">전체</option>
              <option value="CANCEL">수강취소</option>
              <option value="ENROLL">중도추가</option>
              <option value="DEPT_BATCH">부서일괄</option>
              <option value="INDIVIDUAL">개별조정</option>
              <option value="LEGACY">기존 기록</option>
            </Select>
          </Field>
          <Button onClick={reset}>초기화</Button>
          <Button
            small
            onClick={() => {
              setFrom(todayISO().slice(0, 8) + '01')
              setTo(todayISO())
            }}
            title="이번 달 1일부터 오늘까지"
          >
            이번 달
          </Button>
        </div>
        <div className="toolbar__note">
          부서는 <b>학생을 찾는 조건</b>입니다. 찾은 학생의 줄에는 그 기간 안의{' '}
          <b>모든 부서</b> {이름}이 더해집니다. 줄을 누르면 부서별로 갈라 봅니다.
        </div>
        <div className="toolbar__note">
          학생 <b>{report?.students ?? 0}명</b> · {이름} <b>{report?.count ?? 0}건</b> · 합계{' '}
          <b style={{ color: 'var(--navy-800)' }}>{won(report?.total ?? 0)}원</b>
          {cond && <> · 조건 {cond}</>}
        </div>

        <DataTable
          rows={rows}
          columns={columns}
          getId={(r) => r.studentId}
          activeId={detail?.studentId ?? null}
          onRowClick={(r) => setDetail(r)}
          empty={
            view.isLoading
              ? '불러오는 중…'
              : `조건에 맞는 ${이름} 기록이 없습니다. 수강생 명단에서 학생을 추가하거나 취소할 때 대상으로 체크하면 여기에 쌓입니다.`
          }
          foot={
            <>
              <span>
                학생 <b>{rows.length}</b>명 — 줄을 누르면 부서별 상세가 열립니다
              </span>
              <span className="toolbar__spacer" />
              {items.map((it) => (
                <span key={it.code}>
                  {it.name} <b>{won(feeOf(report?.fees ?? [], it.code))}</b>
                </span>
              ))}
              <span>
                합계 <b style={{ color: 'var(--navy-800)' }}>{won(report?.total ?? 0)}</b>
              </span>
            </>
          }
        />
      </Card>

      {detail && (
        <DetailModal
          kind={이름}
          row={detail}
          rows={details.filter((a) => a.studentId === detail.studentId)}
          items={items}
          onClose={() => setDetail(null)}
          onRemove={(a) => setRemoving(a)}
          workspaceId={wsId}
        />
      )}

      {showDiffs && (
        <DiffModal
          workspaceId={wsId}
          onClose={() => setShowDiffs(false)}
          onDone={() => void qc.invalidateQueries()}
        />
      )}

      {showBatches && (
        <BatchModal
          workspaceId={wsId}
          onClose={() => setShowBatches(false)}
          onDone={() => void qc.invalidateQueries()}
        />
      )}

      {removing && (
        <RemoveConfirm
          target={removing}
          busy={remove.isPending}
          onClose={() => setRemoving(null)}
          onConfirm={() => remove.mutate(removing.id)}
        />
      )}
    </div>
  )
}

/** 한 학생의 부서별 상세. 목록에 이미 실려 온 자료를 걸러 쓴다. */
function DetailModal({
  kind,
  row,
  rows,
  items,
  onClose,
  onRemove,
  workspaceId,
}: {
  kind: string
  row: StudentSumRow
  rows: Adjustment[]
  items: { code: string; name: string }[]
  onClose: () => void
  onRemove: (a: Adjustment) => void
  workspaceId: number | null
}) {
  const feeOf = (a: Adjustment, code: string) =>
    a.fees.find((f) => f.itemCode === code)?.amount ?? 0
  const [funding, setFunding] = useState<Adjustment | null>(null)
  const fundTotals = useQuery({
    queryKey: ['refund-fund-totals', workspaceId],
    queryFn: () => api.refundFundTotals(workspaceId!),
    enabled: workspaceId != null && rows.some((a) => a.kind === 'REFUND'),
  })
  const fundOf = (id: number) => fundTotals.data?.find((t) => t[0] === id)

  return (
    <Modal wide title={`${studentLabel(row)} — 부서별 ${kind}`} onClose={onClose}>
      <div className="tableWrap">
        <table className="table">
          <thead>
            <tr>
              <th className="left" style={{ width: 150 }}>
                부서
              </th>
              {items.map((it) => (
                <th key={it.code} className="num" style={{ width: 92 }}>
                  {it.name}
                </th>
              ))}
              <th className="num" style={{ width: 104 }}>
                합계
              </th>
              <th style={{ width: 104 }}>발생일</th>
              <th style={{ width: 84 }}>발생 유형</th>
              <th className="left" style={{ width: 150 }}>
                사유 · 메모
              </th>
              <th style={{ width: 70 }} />
            </tr>
          </thead>
          <tbody>
            {rows.map((a) => (
              <tr key={a.id}>
                <td className="left">
                  {a.deptLabel}
                  {a.needsCheck && (
                    <span className="tag tag--warn" style={{ marginLeft: 6 }}>
                      확인 필요
                    </span>
                  )}
                </td>
                {items.map((it) => (
                  <td key={it.code} className="num">
                    {won(feeOf(a, it.code))}
                  </td>
                ))}
                <td className="num">
                  <b>{won(a.total)}</b>
                </td>
                <td>{a.occurredOn}</td>
                <td>
                  <span className="tag tag--plain">{SOURCE_TEXT[a.source] ?? a.source}</span>
                </td>
                <td className="left">
                  {a.note || <span className="muted">—</span>}
                  {a.kind === 'REFUND' && fundOf(a.id) && (
                    <div className="hint" style={{ marginTop: 2 }}>
                      재원 지정 · 수익자 {won(a.total - fundOf(a.id)![1] - fundOf(a.id)![2])}
                      {fundOf(a.id)![1] > 0 && ` · 이용권 ${won(fundOf(a.id)![1])}`}
                      {fundOf(a.id)![2] > 0 && ` · 자유수강권 ${won(fundOf(a.id)![2])}`}
                    </div>
                  )}
                </td>
                <td style={{ whiteSpace: 'nowrap' }}>
                  {a.kind === 'REFUND' && a.total > 0 && (
                    <Button
                      small
                      onClick={() => setFunding(a)}
                      title="방과후드림 환불 결과에 맞춰 수익자 · 이용권 · 자유수강권별 환불액을 정합니다"
                    >
                      재원
                    </Button>
                  )}{' '}
                  {/* 부서 일괄 기록도 한 건씩 지울 수 있다 — 18명 가운데 1명만 잘못된
                      경우가 있다. 남은 기록은 묶음 번호를 그대로 지녀, 왜 함께
                      생겼는지는 [일괄 조정]에서 계속 보인다. 통째로 지우려면 거기서 한다. */}
                  <Button small variant="danger" onClick={() => onRemove(a)}>
                    삭제
                  </Button>
                </td>
              </tr>
            ))}
            <tr style={{ background: 'var(--blue-50)' }}>
              <td className="left">
                <b>합계</b>
              </td>
              {items.map((it) => (
                <td key={it.code} className="num">
                  <b>{won(row.fees.find((f) => f.itemCode === it.code)?.amount ?? 0)}</b>
                </td>
              ))}
              <td className="num">
                <b style={{ color: 'var(--navy-800)' }}>{won(row.total)}</b>
              </td>
              <td colSpan={3} />
            </tr>
          </tbody>
        </table>
      </div>

      {rows.some((a) => a.kind === 'REFUND') && (
        <>
          <div style={{ fontWeight: 700, margin: '14px 0 6px' }}>환불 계산 근거</div>
          <div className="tableWrap">
            <table className="table">
              <thead>
                <tr>
                  <th className="left" style={{ width: 150 }}>
                    부서
                  </th>
                  <th style={{ width: 90 }}>항목</th>
                  <th className="num">취소 직전</th>
                  <th className="num">취소 후 징수</th>
                  <th className="num">환불액</th>
                </tr>
              </thead>
              <tbody>
                {rows
                  .filter((a) => a.kind === 'REFUND')
                  .flatMap((a) =>
                    a.fees.map((f) => (
                      <tr key={`${a.id}-${f.itemCode}`}>
                        <td className="left">{a.deptLabel}</td>
                        <td>{f.itemName}</td>
                        <td className="num">{won(f.baseAmount)}</td>
                        <td className="num">{won(f.baseAmount - f.amount)}</td>
                        <td className="num">
                          <b>{won(f.amount)}</b>
                        </td>
                      </tr>
                    )),
                  )}
              </tbody>
            </table>
          </div>
        </>
      )}

      <div className="hint" style={{ marginTop: 10, lineHeight: 1.8 }}>
        {rows.some((a) => a.studentLabelAt !== studentLabel(row) || a.deptLabelAt !== a.deptLabel) && (
          <>
            <b>등록 당시 표시</b>{' '}
            {rows
              .map((a) => `${a.studentLabelAt} / ${a.deptLabelAt}`)
              .filter((v, i, arr) => arr.indexOf(v) === i)
              .join(' · ')}
            <br />
          </>
        )}
        {rows.some((a) => a.kind === 'REFUND' && a.enrollmentStatus === 'ACTIVE') && (
          <>
            <b style={{ color: 'var(--red-600)' }}>
              환불 기록이 있는 수강이 다시 수강중입니다.
            </b>{' '}
            되돌린 뒤라면 이 환불이 아직 필요한지 확인해 주세요.
            <br />
          </>
        )}
        금액을 고치려면 [수강 관리 › 수강생 명단]에서 하세요. 여기 금액은 저절로 따라
        바뀌지 않고, 달라지면 확인을 구합니다.
      </div>
      {funding && <RefundFundModal target={funding} onClose={() => setFunding(null)} />}
    </Modal>
  )
}

/**
 * 환불 재원 지정 (v0.1.13).
 *
 * 항목마다 이용권 · 자유수강권 환불액을 적으면 수익자 환불액은 `환불액 − 지원금 몫`
 * 으로 저절로 정해진다 — 그래서 재원 합계는 언제나 총 환불액과 같다. 지정하지
 * 않으면 수익자 우선(예전 그대로)이다. 저장하면 이 작업공간 정산이 낡음이 된다.
 */
export function defaultSplit(it: RefundFundItem): { voucher: number; freeVoucher: number } {
  // 수익자 우선 → 남으면 이용권 → 자유수강권 (환불 전 재원 금액 안에서)
  let left = it.refund - Math.min(it.refund, it.preSelfPay)
  const voucher = Math.min(left, it.preVoucher)
  left -= voucher
  const freeVoucher = Math.min(left, it.preFreeVoucher)
  return { voucher, freeVoucher }
}

export function splitProblem(it: RefundFundItem, voucher: number, freeVoucher: number): string | null {
  const self = it.refund - voucher - freeVoucher
  if (voucher < 0 || freeVoucher < 0) return '음수는 넣을 수 없습니다.'
  if (self < 0) return `지원금 환불액이 총 환불액 ${won(it.refund)}원을 넘습니다.`
  if (voucher > it.preVoucher) return `이용권 사용액 ${won(it.preVoucher)}원보다 많습니다.`
  if (freeVoucher > it.preFreeVoucher) return `자유수강권 사용액 ${won(it.preFreeVoucher)}원보다 많습니다.`
  if (self > it.preSelfPay) return `수익자 부담금 ${won(it.preSelfPay)}원보다 많이 환불합니다.`
  return null
}

function RefundFundModal({ target, onClose }: { target: Adjustment; onClose: () => void }) {
  const qc = useQueryClient()
  const toast = useToast()
  const view = useQuery({
    queryKey: ['refund-fund', target.id],
    queryFn: () => api.refundFundView(target.id),
  })
  const [edit, setEdit] = useState<Record<string, { voucher: number; freeVoucher: number }>>({})
  const items = view.data?.items ?? []
  const valueOf = (it: RefundFundItem) =>
    edit[it.itemCode] ??
    (view.data?.customized ? { voucher: it.voucher, freeVoucher: it.freeVoucher } : defaultSplit(it))
  const set = (it: RefundFundItem, patch: Partial<{ voucher: number; freeVoucher: number }>) =>
    setEdit((e) => ({ ...e, [it.itemCode]: { ...valueOf(it), ...patch } }))

  const rowsCalc = items.map((it) => {
    const v = valueOf(it)
    return { it, ...v, self: it.refund - v.voucher - v.freeVoucher, problem: splitProblem(it, v.voucher, v.freeVoucher) }
  })
  const sum = (f: (r: (typeof rowsCalc)[number]) => number) => rowsCalc.reduce((s, r) => s + f(r), 0)
  const bad = rowsCalc.some((r) => r.problem)
  const hasVoucher = items.some((it) => it.preVoucher > 0)
  const hasFree = items.some((it) => it.preFreeVoucher > 0)

  const save = useMutation({
    mutationFn: (reset: boolean) =>
      api.refundFundSave(
        target.id,
        rowsCalc.map((r) => ({
          itemCode: r.it.itemCode,
          voucher: reset ? 0 : r.voucher,
          freeVoucher: reset ? 0 : r.freeVoucher,
        })),
      ),
    onSuccess: () => {
      toast.ok('환불 재원을 저장했습니다. 정산 데이터를 다시 생성해 주세요.')
      void qc.invalidateQueries()
      onClose()
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  return (
    <Modal
      wide
      title={`환불 재원 지정 — ${target.studentLabelAt} / ${target.deptLabel}`}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>닫기</Button>
          {view.data?.customized && (
            <Button disabled={save.isPending} onClick={() => save.mutate(true)}
              title="지정을 지우고 수익자 우선(기본값)으로 되돌립니다">
              기본값(수익자 우선)으로
            </Button>
          )}
          <Button variant="primary" disabled={bad || save.isPending || !view.data} onClick={() => save.mutate(false)}>
            저장
          </Button>
        </>
      }
    >
      {view.isError && <Notice tone="bad">{errorMessage(view.error)}</Notice>}
      <div style={{ marginBottom: 8 }}>
        총 환불액 <b>{won(target.total)}원</b>
        {view.data && !view.data.customized && <span className="tag tag--plain" style={{ marginLeft: 8 }}>기본값 · 수익자 우선</span>}
      </div>
      <div className="tableWrap">
        <table className="table">
          <thead>
            <tr>
              <th style={{ width: 90 }}>항목</th>
              <th className="num">총 환불</th>
              <th className="num">수익자 부담금</th>
              <th className="num">방과후 이용권</th>
              <th className="num">자유수강권</th>
              <th className="left">확인</th>
            </tr>
          </thead>
          <tbody>
            {rowsCalc.map((r) => (
              <tr key={r.it.itemCode}>
                <td>{r.it.itemName}</td>
                <td className="num"><b>{won(r.it.refund)}</b></td>
                <td className="num">
                  {won(r.self)}
                  <div className="hint">환불 전 {won(r.it.preSelfPay)}</div>
                </td>
                <td className="num">
                  <MoneyInput
                    value={r.voucher}
                    disabled={r.it.preVoucher === 0 && r.voucher === 0}
                    onValue={(n) => set(r.it, { voucher: n })}
                    style={{ width: 100 }}
                  />
                  <div className="hint">환불 전 {won(r.it.preVoucher)}</div>
                </td>
                <td className="num">
                  <MoneyInput
                    value={r.freeVoucher}
                    disabled={r.it.preFreeVoucher === 0 && r.freeVoucher === 0}
                    onValue={(n) => set(r.it, { freeVoucher: n })}
                    style={{ width: 100 }}
                  />
                  <div className="hint">환불 전 {won(r.it.preFreeVoucher)}</div>
                </td>
                <td className="left">
                  {r.problem ? <span style={{ color: 'var(--red-600)' }}>{r.problem}</span> : <span className="muted">✓</span>}
                </td>
              </tr>
            ))}
            <tr style={{ background: 'var(--blue-50)' }}>
              <td><b>합계</b></td>
              <td className="num"><b>{won(sum((r) => r.it.refund))}</b></td>
              <td className="num"><b>{won(sum((r) => r.self))}</b></td>
              <td className="num"><b>{won(sum((r) => r.voucher))}</b></td>
              <td className="num"><b>{won(sum((r) => r.freeVoucher))}</b></td>
              <td />
            </tr>
          </tbody>
        </table>
      </div>
      <div className="hint" style={{ marginTop: 10, lineHeight: 1.8 }}>
        방과후드림의 실제 환불 결과에 맞춰 <b>이용권 · 자유수강권 환불액</b>을 적으세요. 수익자
        환불액은 나머지로 저절로 정해집니다.
        {!hasVoucher && !hasFree && ' 이 학생은 환불 전 지원금 사용액이 없어 수익자 환불만 됩니다.'}
        <br />
        저장하면 이 작업공간의 정산이 <b>재정산 필요</b>가 되고, 다시 정산하면 재원별 배분과
        지원금 사용 대장에 반영됩니다. 기록을 지우면 재원 지정도 함께 지워집니다.
      </div>
    </Modal>
  )
}

/**
 * 변경내역 확인.
 *
 * **자동으로 반영하지 않는다.** 무엇이 어떻게 달라졌는지 보여 주고, 기록마다
 * 사람이 [기존 금액 유지] 또는 [현재 금액 반영]을 고른다.
 */
function DiffModal({
  workspaceId,
  onClose,
  onDone,
}: {
  workspaceId: number
  onClose: () => void
  onDone: () => void
}) {
  const toast = useToast()
  const qc = useQueryClient()
  const list = useQuery({
    queryKey: ['adjustment-diffs', workspaceId],
    queryFn: () => api.adjustmentDiffs(workspaceId),
  })

  const act = useMutation({
    mutationFn: ({ ids, mode }: { ids: number[]; mode: 'KEEP' | 'APPLY' }) =>
      api.adjustmentConfirm(ids, mode),
    onSuccess: (n, v) => {
      toast.ok(
        v.mode === 'KEEP'
          ? `${n}건을 기존 금액 그대로 두었습니다.`
          : `${n}건을 현재 금액으로 바꾸었습니다.`,
      )
      void qc.invalidateQueries()
      onDone()
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  const rows = list.data ?? []
  // 기록 단위로 묶는다 — 고르는 것은 칸이 아니라 기록이다
  const groups = useMemo(() => {
    const map = new Map<number, AdjustmentDiff[]>()
    for (const d of rows) {
      const cur = map.get(d.adjustmentId) ?? []
      cur.push(d)
      map.set(d.adjustmentId, cur)
    }
    return [...map.entries()]
  }, [rows])

  return (
    <Modal
      wide
      title="변경내역 확인"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>닫기</Button>
          <Button
            disabled={groups.length === 0 || act.isPending}
            onClick={() => act.mutate({ ids: groups.map(([id]) => id), mode: 'KEEP' })}
          >
            모두 기존 금액 유지
          </Button>
        </>
      }
    >
      {groups.length === 0 ? (
        <Empty title="확인할 것이 없습니다">모든 기록이 지금 금액과 맞습니다.</Empty>
      ) : (
        <>
          <Notice tone="info">
            수강생 명단에서 금액이 바뀌었습니다. <b>프로그램이 저절로 바꾸지 않습니다</b> —
            이미 그 금액으로 안내하셨다면 [기존 금액 유지]를, 지금 금액이 맞다면 [현재 금액
            반영]을 고르세요.
          </Notice>

          {groups.map(([id, cells]) => {
            const head = cells[0]
            const 환불 = head.kind === 'REFUND'
            const 음수 = cells.some((c) => c.negative)
            return (
              <div
                key={id}
                style={{
                  marginTop: 12,
                  padding: 12,
                  border: '1px solid var(--gray-200)',
                  borderRadius: 8,
                }}
              >
                <div style={{ fontWeight: 700 }}>
                  {head.studentLabel} / {head.deptLabel}{' '}
                  <span className={`tag tag--${환불 ? 'plain' : 'free'}`} style={{ marginLeft: 6 }}>
                    {환불 ? '환불' : '추가징수'}
                  </span>
                  <span className="hint" style={{ marginLeft: 6 }}>
                    {head.occurredOn}
                  </span>
                </div>

                <div className="tableWrap" style={{ marginTop: 8 }}>
                  <table className="table">
                    <thead>
                      <tr>
                        <th style={{ width: 90 }}>항목</th>
                        {환불 && <th className="num">취소 직전</th>}
                        <th className="num">등록 당시 원본</th>
                        <th className="num">현재 원본</th>
                        <th className="num">등록 금액</th>
                        <th className="num">현재 기준</th>
                      </tr>
                    </thead>
                    <tbody>
                      {cells.map((c) => (
                        <tr key={c.itemCode}>
                          <td>{c.itemName}</td>
                          {환불 && <td className="num">{won(c.baseAmount)}</td>}
                          <td className="num">{won(c.checkedCharge)}</td>
                          <td className="num">{won(c.currentCharge)}</td>
                          <td className="num">{won(c.saved)}</td>
                          <td className="num">
                            {c.negative ? (
                              <b style={{ color: 'var(--red-600)' }}>음수</b>
                            ) : (
                              <b
                                style={{
                                  color:
                                    c.suggested === c.saved
                                      ? undefined
                                      : c.suggested > c.saved
                                        ? 'var(--red-600)'
                                        : 'var(--teal-600)',
                                }}
                              >
                                {won(c.suggested)}
                              </b>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>

                {음수 && (
                  <div style={{ marginTop: 8 }}>
                    <Notice tone="bad">
                      지금 금액으로는 환불액이 음수가 됩니다. 수강생 명단에서 금액을 먼저
                      확인해 주세요. [기존 금액 유지]는 할 수 있습니다.
                    </Notice>
                  </div>
                )}

                <div className="toolbar" style={{ marginTop: 8 }}>
                  <Button small disabled={act.isPending} onClick={() => act.mutate({ ids: [id], mode: 'KEEP' })}>
                    기존 금액 유지
                  </Button>
                  <Button
                    small
                    variant="primary"
                    disabled={act.isPending || 음수}
                    onClick={() => act.mutate({ ids: [id], mode: 'APPLY' })}
                  >
                    현재 금액으로 반영
                  </Button>
                </div>
              </div>
            )
          })}
        </>
      )}
    </Modal>
  )
}

/**
 * 부서 일괄 묶음 (v0.1.9).
 *
 * '이 18건이 왜 한꺼번에 생겼는가'를 보여 주고, 잘못 등록한 묶음을 학생마다
 * 찾아가지 않고 **한 번에** 지운다.
 *
 * 묶음을 지우면 딸린 기록마다 **그 기록이 만든 차액만큼** 학생 금액을 되돌린다
 * (원래 금액으로 덮지 않는다). 한 학생이라도 안전하게 되돌릴 수 없으면 묶음
 * 전체를 지우지 않는다. 부서 기준금액은 건드리지 않는다.
 */
function BatchModal({
  workspaceId,
  onClose,
  onDone,
}: {
  workspaceId: number
  onClose: () => void
  onDone: () => void
}) {
  const toast = useToast()
  const [removing, setRemoving] = useState<BillingBatch | null>(null)

  const list = useQuery({
    queryKey: ['adjustment-batches', workspaceId],
    queryFn: () => api.adjustmentBatches(workspaceId),
  })

  const remove = useMutation({
    mutationFn: (id: number) => api.adjustmentBatchDelete(id),
    onSuccess: (n) => {
      toast.ok(`일괄 조정 ${n}건을 지우고 대상 학생의 금액을 되돌렸습니다.`)
      setRemoving(null)
      void list.refetch()
      onDone()
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  const rows = list.data ?? []

  return (
    <>
      <Modal wide title="부서 일괄 조정" onClose={onClose} footer={<Button onClick={onClose}>닫기</Button>}>
        {list.isLoading && <div className="hint">불러오는 중…</div>}
        {rows.length === 0 && !list.isLoading && (
          <Empty title="부서 일괄 조정이 없습니다">
            [부서정보]에서 부서금액을 반영할 때 ‘추가징수·환불 대상으로 등록’을 고르면 여기에
            묶음으로 남습니다.
          </Empty>
        )}
        {rows.length > 0 && (
          <table className="table">
            <thead>
              <tr>
                <th style={{ width: 104 }}>발생일</th>
                <th>부서</th>
                <th className="left">사유</th>
                <th className="num">학생</th>
                <th className="num">환불</th>
                <th className="num">추가징수</th>
                <th style={{ width: 92 }} />
              </tr>
            </thead>
            <tbody>
              {rows.map((b) => (
                <tr key={b.id}>
                  <td>{b.occurredOn}</td>
                  <td>{b.deptLabel}</td>
                  <td className="left">{b.note}</td>
                  <td className="num">{b.students}명</td>
                  <td className="num">{b.refundTotal > 0 ? `${won(b.refundTotal)}원` : '—'}</td>
                  <td className="num">
                    {b.additionalTotal > 0 ? `${won(b.additionalTotal)}원` : '—'}
                  </td>
                  <td>
                    <Button small variant="danger" onClick={() => setRemoving(b)}>
                      묶음 삭제
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        <div className="hint" style={{ marginTop: 8 }}>
          합계는 묶음에 딸린 기록을 더한 값입니다. 한 건씩 지운 기록은 여기서도 빠집니다.
        </div>
      </Modal>

      {removing && (
        <BatchRemoveConfirm
          batch={removing}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(removing.id)}
          onClose={() => setRemoving(null)}
        />
      )}
    </>
  )
}

/**
 * 기록 하나 삭제 확인.
 *
 * 지우기 전에 서버에 '지우면 금액이 어떻게 되는가'를 묻는다. 차액 기록인데 그 뒤
 * 금액이 따로 바뀌었으면 막는 까닭을 보여 주고 확인 단추를 잠근다.
 */
function RemoveConfirm({
  target,
  busy,
  onClose,
  onConfirm,
}: {
  target: Adjustment
  busy: boolean
  onClose: () => void
  onConfirm: () => void
}) {
  const preview = useQuery({
    queryKey: ['adjustment-delete-preview', target.id],
    queryFn: () => api.adjustmentDeletePreview([target.id]),
  })
  const r = preview.data?.rows[0]

  return (
    <Confirm
      danger
      title="기록 삭제"
      message={
        <>
          <b>{target.studentLabelAt}</b> / {target.deptLabelAt} 의{' '}
          {target.kind === 'REFUND' ? '환불' : '추가징수'} 기록({won(target.total)}원)을 지웁니다.
          <div style={{ marginTop: 8 }}>
            {preview.isLoading && <span className="hint">금액 확인 중…</span>}
            {preview.isError && <Notice tone="bad">{errorMessage(preview.error)}</Notice>}
            {r && r.blocked && <Notice tone="bad">{r.blocked}</Notice>}
            {r && !r.blocked && (
              <span>
                {r.reverts ? <b>{revertSentence(r, won)}</b> : revertSentence(r, won)}
              </span>
            )}
          </div>
          <div className="hint" style={{ marginTop: 6 }}>
            돈이 오간 기록이므로 지운 뒤에는 기록을 되살릴 수 없습니다.
          </div>
        </>
      }
      confirmText="지우기"
      busy={busy}
      disabled={!r || !!r.blocked}
      onClose={onClose}
      onConfirm={onConfirm}
    />
  )
}

/** 묶음 삭제 확인 — 대상 학생 수·조정 총액·원복 후 금액을 미리 보여 준다. */
function BatchRemoveConfirm({
  batch,
  busy,
  onClose,
  onConfirm,
}: {
  batch: BillingBatch
  busy: boolean
  onClose: () => void
  onConfirm: () => void
}) {
  const preview = useQuery({
    queryKey: ['adjustment-batch-delete-preview', batch.id],
    queryFn: () => api.adjustmentBatchDeletePreview(batch.id),
  })
  const p = preview.data
  const blockedRows = p?.rows.filter((r) => r.blocked) ?? []
  const shift = p ? revertShift(p) : 0

  return (
    <Confirm
      danger
      title="일괄 조정 삭제"
      confirmText="묶음 삭제"
      message={
        <>
          <b>
            {batch.deptLabel} · {batch.occurredOn}
          </b>{' '}
          ({batch.note})의 기록 <b>{batch.count}건</b>을 한 번에 지웁니다.
          {preview.isLoading && <div className="hint">금액 확인 중…</div>}
          {preview.isError && <Notice tone="bad">{errorMessage(preview.error)}</Notice>}
          {p && (
            <>
              <div style={{ marginTop: 8 }}>
                <b>{batchRevertSentence(p)}</b>
              </div>
              <table className="table" style={{ marginTop: 8 }}>
                <tbody>
                  <tr>
                    <td className="left">대상 학생</td>
                    <td className="num">{p.students}명</td>
                  </tr>
                  {p.refundTotal > 0 && (
                    <tr>
                      <td className="left">지울 환불 총액</td>
                      <td className="num">{won(p.refundTotal)}원</td>
                    </tr>
                  )}
                  {p.additionalTotal > 0 && (
                    <tr>
                      <td className="left">지울 추가징수 총액</td>
                      <td className="num">{won(p.additionalTotal)}원</td>
                    </tr>
                  )}
                  {!p.blocked && (
                    <tr>
                      <td className="left">원복 후 학생 금액 합계</td>
                      <td className="num">
                        {shift >= 0 ? '+' : '−'}
                        {won(Math.abs(shift))}원
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
              {!p.blocked && p.rows.length > 0 && (
                <div style={{ maxHeight: 180, overflow: 'auto', marginTop: 8 }}>
                  <table className="table">
                    <thead>
                      <tr>
                        <th className="left">학생</th>
                        <th className="num">지금</th>
                        <th className="num">원복 후</th>
                      </tr>
                    </thead>
                    <tbody>
                      {p.rows.map((r) => (
                        <tr key={r.adjustmentId}>
                          <td className="left">{r.studentLabel}</td>
                          <td className="num">{won(r.chargeBefore)}원</td>
                          <td className="num">{won(r.chargeAfter)}원</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
              {p.blocked && (
                <div style={{ marginTop: 8 }}>
                  <Notice tone="bad">
                    아래 학생은 금액을 자동으로 되돌릴 수 없어 묶음을 지우지 않습니다. 이
                    학생의 기록을 먼저 확인해 정정하거나 한 건씩 정리해 주세요.
                    <ul style={{ margin: '6px 0 0', paddingLeft: 18 }}>
                      {blockedRows.map((r) => (
                        <li key={r.adjustmentId}>
                          <b>{r.studentLabel}</b> — {r.blocked}
                        </li>
                      ))}
                    </ul>
                  </Notice>
                </div>
              )}
              <div className="hint" style={{ marginTop: 6 }}>
                부서 기준금액은 바뀌지 않습니다. 금액을 되돌린 학생은 [부서정보]에서
                ‘학생별 수정’으로 보일 수 있습니다.
              </div>
            </>
          )}
        </>
      }
      busy={busy}
      disabled={!p || p.blocked}
      onConfirm={onConfirm}
      onClose={onClose}
    />
  )
}
