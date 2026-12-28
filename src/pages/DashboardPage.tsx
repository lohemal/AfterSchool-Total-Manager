/** 대시보드 — 지금 작업공간의 운영 현황과 다른 작업공간 대비 수강생 변동. */

import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { DashExportModal } from '@/components/DashExportModal'
import { DataTable, type Column } from '@/components/DataTable'
import { DeptChangeModal } from '@/components/DeptChangeModal'
import { Button, Card, Notice, Search, Select } from '@/components/ui'
import { WorkspacePicker } from '@/components/WorkspacePicker'
import { api, errorMessage } from '@/ipc/api'
import type { DashCompare, DashDeptRow } from '@/ipc/types'
import {
  conditionText,
  DASH_SORTS,
  deltaTone,
  effectivePicks,
  loadPicks,
  percent,
  shortLabels,
  signed,
  statusLabel,
  storePicks,
  sumRows,
  viewRows,
  type DashSort,
  type DashSum,
} from '@/lib/dashboard'
import { won } from '@/lib/format'
import { useApp } from '@/lib/useApp'

export function DashboardPage() {
  const app = useApp()
  const wsId = app.workspaceId
  /** 고른 비교 작업공간 — 작업공간마다 이 PC 에 기억한다 */
  const [picks, setPicks] = useState(loadPicks)
  // 목록은 날짜순이라 현재 작업공간의 앞쪽이 곧 견줄 수 있는 것들이다.
  const at = app.workspaces.findIndex((w) => w.id === wsId)
  const compareIds = effectivePicks(
    app.workspaces.slice(0, Math.max(at, 0)).map((w) => w.id),
    wsId === null ? undefined : picks[wsId],
  )
  function pick(ids: number[]) {
    if (wsId === null) return
    const next = { ...picks, [wsId]: ids }
    setPicks(next)
    storePicks(next)
  }

  const students = useQuery({
    queryKey: ['students-all', app.yearId],
    queryFn: () => api.studentList(app.yearId, {}),
  })
  const voucher = useQuery({
    queryKey: ['eligibility', app.yearId, 'VOUCHER', ''],
    queryFn: () => api.eligibilityList(app.yearId, 'VOUCHER'),
  })
  const free = useQuery({
    queryKey: ['eligibility', app.yearId, 'FREE_VOUCHER', ''],
    queryFn: () => api.eligibilityList(app.yearId, 'FREE_VOUCHER'),
  })
  const departments = useQuery({
    queryKey: ['departments', wsId, ''],
    queryFn: () => api.departmentList(wsId!),
    enabled: wsId !== null,
  })
  const compare = useQuery({
    queryKey: ['dashboard-compare', wsId, compareIds],
    queryFn: () => api.dashboardCompare(wsId!, compareIds),
    enabled: wsId !== null,
    // 비교 대상만 바꿀 때 표와 고르는 칸이 깜빡이며 사라지지 않게 한다.
    placeholderData: (prev) => (prev?.periods[prev.periods.length - 1].id === wsId ? prev : undefined),
  })
  const current = wsId === null ? { students: 0, enrollments: 0 } : compare.data?.totals[compare.data.totals.length - 1]

  return (
    <div className="page">
      <div className="page__head">
        <div>
          <h1 className="page__title">대시보드</h1>
          <p className="page__desc">
            {app.year?.name}
            {app.workspace ? ` · ${app.workspace.name} (${app.workspace.startDate} ~ ${app.workspace.endDate})` : ''}
          </p>
        </div>
      </div>

      <div className="stat" style={{ marginBottom: 14 }}>
        <div className="stat__item">
          <div className="stat__label">전교생</div>
          <div className="stat__value">{won(students.data?.length ?? 0)}</div>
          <div className="stat__sub">학년도 전체</div>
        </div>
        <div className="stat__item">
          <div className="stat__label">방과후 이용권 대상</div>
          <div className="stat__value">{won(voucher.data?.rows.length ?? 0)}</div>
          <div className="stat__sub">
            {voucher.data?.mismatchCount ? `대상학년 확인 필요 ${voucher.data.mismatchCount}명` : ' '}
          </div>
        </div>
        <div className="stat__item">
          <div className="stat__label">자유수강권 대상</div>
          <div className="stat__value">{won(free.data?.rows.length ?? 0)}</div>
          <div className="stat__sub">&nbsp;</div>
        </div>
        <div className="stat__item">
          <div className="stat__label">부서</div>
          <div className="stat__value">{won(departments.data?.length ?? 0)}</div>
          <div className="stat__sub">{app.workspace?.name ?? '작업공간 없음'}</div>
        </div>
        <div className="stat__item">
          <div className="stat__label">실수강 학생 수</div>
          <div className="stat__value">{current ? `${won(current.students)}명` : '—'}</div>
          <div className="stat__sub">여러 부서를 들어도 1명</div>
        </div>
        <div className="stat__item">
          <div className="stat__label">수강 건수</div>
          <div className="stat__value">{current ? `${won(current.enrollments)}건` : '—'}</div>
          <div className="stat__sub">부서마다 1건씩</div>
        </div>
      </div>

      {compare.isError && <Notice tone="bad">{errorMessage(compare.error)}</Notice>}
      {wsId !== null && compare.data && (
        <>
          <TotalsCard data={compare.data} picked={compareIds} onPick={pick} />
          <DeptCard data={compare.data} />
        </>
      )}
    </div>
  )
}

const TONE_COLOR = { up: 'var(--teal-600)', down: 'var(--red-600)', same: 'var(--gray-500)' }

function Delta({ n }: { n: number | null }) {
  if (n === null) return <>—</>
  return <b style={{ color: TONE_COLOR[deltaTone(n)] }}>{signed(n)}</b>
}

function TotalsCard({
  data,
  picked,
  onPick,
}: {
  data: DashCompare
  picked: number[]
  onPick: (ids: number[]) => void
}) {
  const { periods, totals } = data
  const heads = shortLabels(periods.map((p) => p.label))
  const many = periods.length > 1
  const end = periods.length - 1
  const lines = [
    { label: '실수강 학생 수', values: totals.map((t) => t.students) },
    { label: '수강 건수', values: totals.map((t) => t.enrollments) },
    { label: '운영 부서', values: totals.map((t) => t.departments) },
  ]

  return (
    <Card
      title="전체 수강 현황 비교"
      flush
      actions={
        data.candidates.length > 0 && (
          <WorkspacePicker candidates={data.candidates} picked={picked} onPick={onPick} />
        )
      }
    >
      <div className="dashBasis">
        {many ? (
          <>
            <b>
              증감 기준: {periods[0].label} → {periods[end].label}
            </b>
            {periods.length > 2 && ' · 고른 작업공간끼리만 비교합니다.'}
          </>
        ) : data.candidates.length > 0 ? (
          '비교할 작업공간을 고르지 않아 현재 작업공간만 표시합니다.'
        ) : (
          '비교할 이전 작업공간이 없어 현재 작업공간만 표시합니다.'
        )}
      </div>
      <div className="tableWrap dashTable">
        <table className="table">
          <thead>
            <tr>
              <th className="left">구분</th>
              {heads.map((h, i) => (
                <th
                  key={periods[i].id}
                  className={i === end ? 'num now' : 'num'}
                  title={`${periods[i].label} (${periods[i].startDate} ~ ${periods[i].endDate})`}
                >
                  {i === end ? `현재: ${h}` : h}
                </th>
              ))}
              {many && <th className="num">증감</th>}
              {many && <th className="num">증감률</th>}
            </tr>
          </thead>
          <tbody>
            {lines.map((l) => (
              <tr key={l.label}>
                <td className="left">{l.label}</td>
                {l.values.map((n, i) => (
                  <td key={periods[i].id} className={i === end ? 'num now' : 'num'}>
                    {won(n)}
                  </td>
                ))}
                {many && (
                  <td className="num">
                    <Delta n={l.values[end] - l.values[0]} />
                  </td>
                )}
                {many && <td className="num">{percent(l.values[0], l.values[end])}</td>}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Card>
  )
}

const STATUS_TONE = {
  BOTH: 'tag--plain',
  PAUSED: 'tag--warn',
  CURRENT_ONLY: 'tag--voucher',
  PREVIOUS_ONLY: 'tag--warn',
  MIDDLE_ONLY: 'tag--warn',
  CHECK: 'tag--bad',
}

function DeptCard({ data }: { data: DashCompare }) {
  const [search, setSearch] = useState('')
  const [changedOnly, setChangedOnly] = useState(false)
  const [sort, setSort] = useState<DashSort>('DEFAULT')
  const [activeId, setActiveId] = useState<number | null>(null)
  const [open, setOpen] = useState<DashDeptRow | null>(null)

  const [exporting, setExporting] = useState(false)

  const { periods } = data
  const heads = shortLabels(periods.map((p) => p.label))
  const end = periods.length - 1
  const many = end > 0
  const compareIds = periods.slice(0, end).map((p) => p.id)
  // 견줄 것이 없으면 변동 조건과 정렬은 뜻이 없다
  const onlyChanged = many && changedOnly
  const rows = viewRows(data.rows, {
    search,
    changedOnly: onlyChanged,
    sort: many ? sort : 'DEFAULT',
  })
  const filtered = search.trim() !== '' || onlyChanged
  const checks = data.rows.filter((r) => r.status === 'CHECK').length
  const dash = (n: number | null) => (n === null ? '—' : won(n))

  const columns: Column<DashDeptRow>[] = [
    {
      key: 'label',
      head: '부서·반',
      align: 'left',
      render: (r) => <span title={r.label}>{r.label}</span>,
    },
    ...(many
      ? [
          {
            key: 'status',
            head: '상태',
            render: (r: DashDeptRow) => (
              <span className={`tag ${STATUS_TONE[r.status]}`}>{statusLabel(r.status)}</span>
            ),
          },
        ]
      : []),
    ...periods.map(
      (p, i): Column<DashDeptRow> => ({
        key: `p${p.id}`,
        head: heads[i],
        align: 'num',
        className: i === end ? 'now' : undefined,
        render: (r) => dash(r.counts[i]),
      }),
    ),
    ...(many
      ? ([
          { key: 'delta', head: '증감', align: 'num', render: (r) => <Delta n={r.delta} /> },
          { key: 'new', head: '신규', align: 'num', render: (r) => dash(r.newCount) },
          { key: 'ended', head: '종료', align: 'num', render: (r) => dash(r.endedCount) },
        ] as Column<DashDeptRow>[])
      : []),
    {
      key: 'open',
      head: '상세',
      render: (r) => (
        <Button small onClick={() => setOpen(r)}>
          상세내역 보기
        </Button>
      ),
    },
  ]

  return (
    <Card
      title={many ? '부서·반별 수강생 변동' : '부서·반별 수강 현황'}
      flush
      actions={
        <Button onClick={() => setExporting(true)} disabled={data.rows.length === 0}>
          Excel 내려받기
        </Button>
      }
    >
      <div style={{ padding: '12px 14px' }}>
        <div className="toolbar">
          <Search value={search} onValue={setSearch} placeholder="부서명 검색" width={200} />
          <Select
            aria-label="정렬"
            value={many ? sort : 'DEFAULT'}
            disabled={!many}
            onChange={(e) => setSort(e.target.value as DashSort)}
          >
            {DASH_SORTS.map((s) => (
              <option key={s.value} value={s.value}>
                {s.label}
              </option>
            ))}
          </Select>
          <label style={{ display: 'flex', alignItems: 'center', gap: 6, alignSelf: 'center' }}>
            <input
              type="checkbox"
              checked={onlyChanged}
              disabled={!many}
              onChange={(e) => setChangedOnly(e.target.checked)}
            />
            변동 있는 부서만 보기
          </label>
        </div>
        <div className="toolbar__note">
          {many ? (
            <>
              <b>
                증감·신규·종료 기준: {periods[0].label} → {periods[end].label}
              </b>
              <br />
              부서 행을 더블클릭하면 수강생 변동 상세내역을 확인할 수 있습니다. 신규는 {periods[0].label}
              에 없다가 {periods[end].label}에 그 부서를 듣는 학생, 종료는 그 반대입니다. —는 그때
              운영하지 않은 부서, 0은 수강생이 없는 부서입니다.
            </>
          ) : (
            '부서 행을 더블클릭하면 수강생 명단을 확인할 수 있습니다.'
          )}
        </div>
        {checks > 0 && (
          <div className="toolbar__note">
            ‘확인 필요’ {checks}개 — 표시 이름이 같은 부서가 여럿이거나 부서명·반명을 다르게 나누어
            적어 같은 부서인지 알 수 없습니다. 비교하지 않고 각 작업공간의 인원만 보여 주며, 나머지 기간은 —로 둡니다.
          </div>
        )}
      </div>
      <div className="dashTable">
        <DataTable
          rows={rows}
          columns={columns}
          getId={(r) => r.key}
          activeId={activeId}
          onRowClick={(r) => setActiveId(r.key)}
          onRowDoubleClick={setOpen}
          maxHeight={520}
          empty={filtered ? '조건에 맞는 부서가 없습니다.' : '부서가 없습니다.'}
          foot={
            <div>
              {filtered && (
                <SumLine
                  title={`표시 부서 합계 (${rows.length}/${data.rows.length}개 부서)`}
                  sum={sumRows(rows, periods.length)}
                  heads={heads}
                />
              )}
              <SumLine
                title={`전체 합계 (${data.rows.length}개 부서)`}
                sum={sumRows(data.rows, periods.length)}
                heads={heads}
              />
              <div className="hint">
                부서별 인원의 합계는 수강 건수입니다. 여러 부서를 듣는 학생은 부서마다 세므로 실수강
                학생 수와 다릅니다.
                {checks > 0 && ' 신규·종료 합계에는 ‘확인 필요’ 부서가 들어 있지 않습니다.'}
              </div>
            </div>
          }
        />
      </div>
      {exporting && (
        <DashExportModal
          workspaceId={periods[end].id}
          compareIds={compareIds}
          total={data.rows.length}
          filter={
            filtered
              ? { keys: rows.map((r) => r.key), condition: conditionText(search, onlyChanged) }
              : null
          }
          onClose={() => setExporting(false)}
        />
      )}
      {open && (
        <DeptChangeModal
          workspaceId={periods[end].id}
          compareIds={compareIds}
          row={open}
          onClose={() => setOpen(null)}
        />
      )}
    </Card>
  )
}

function SumLine({ title, sum, heads }: { title: string; sum: DashSum; heads: string[] }) {
  const end = sum.counts.length - 1
  return (
    <div style={{ lineHeight: 1.8 }}>
      <b>{title}</b>
      {sum.counts.map((n, i) => (
        <span key={i}>
          {' '}
          · {heads[i]} <b>{won(n)}</b>건
        </span>
      ))}
      {end > 0 && (
        <>
          {' '}
          · 증감 <Delta n={sum.counts[end] - sum.counts[0]} /> · 신규 {won(sum.joined)} · 종료{' '}
          {won(sum.ended)}
        </>
      )}
    </div>
  )
}
