/** 대시보드 — 지금 작업공간의 운영 현황과 다른 작업공간 대비 수강생 변동. */

import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { DataTable, type Column } from '@/components/DataTable'
import { DeptChangeModal } from '@/components/DeptChangeModal'
import { Button, Card, Notice, Search, Select } from '@/components/ui'
import { api, errorMessage } from '@/ipc/api'
import type { DashCompare, DashDeptRow } from '@/ipc/types'
import {
  DASH_SORTS,
  deltaTone,
  percent,
  rowDelta,
  rowId,
  signed,
  statusLabel,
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
  /** 고른 비교 대상. 작업공간이 바뀌면 다시 직전 작업공간을 쓴다. */
  const [picked, setPicked] = useState<{ wsId: number; compareId: number } | null>(null)
  const compareId =
    picked && picked.wsId === wsId && app.workspaces.some((w) => w.id === picked.compareId)
      ? picked.compareId
      : null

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
    queryKey: ['dashboard-compare', wsId, compareId],
    queryFn: () => api.dashboardCompare(wsId!, compareId),
    enabled: wsId !== null,
    // 비교 대상만 바꿀 때 표와 고르는 칸이 깜빡이며 사라지지 않게 한다.
    placeholderData: (prev) => (prev?.workspace.id === wsId ? prev : undefined),
  })
  const current = wsId === null ? { students: 0, enrollments: 0 } : compare.data?.current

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
          <TotalsCard
            data={compare.data}
            onPick={(id) => setPicked({ wsId, compareId: id })}
          />
          {compare.data.compare && <DeptCard data={compare.data} />}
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

function TotalsCard({ data, onPick }: { data: DashCompare; onPick: (id: number) => void }) {
  const { compare, previous, current } = data
  const lines = previous
    ? [
        { label: '실수강 학생 수', before: previous.students, after: current.students },
        { label: '수강 건수', before: previous.enrollments, after: current.enrollments },
      ]
    : []

  return (
    <Card
      title="전체 수강 현황 비교"
      flush
      actions={
        data.candidates.length > 0 && (
          <label style={{ display: 'flex', alignItems: 'center', gap: 6, whiteSpace: 'nowrap' }}>
            <span className="hint">비교 작업공간</span>
            <Select value={compare?.id ?? ''} onChange={(e) => onPick(Number(e.target.value))}>
              {!compare && (
                <option value="" disabled>
                  선택
                </option>
              )}
              {data.candidates.map((w) => (
                <option key={w.id} value={w.id}>
                  {w.name} ({w.startDate} ~ {w.endDate})
                </option>
              ))}
            </Select>
          </label>
        )
      }
    >
      {!compare ? (
        <div className="table__empty">비교할 이전 작업공간이 없습니다.</div>
      ) : (
        <>
          {data.compareIsLater && (
            <div style={{ padding: '12px 14px 0' }}>
              <Notice tone="warn">
                고른 작업공간({compare.name})은 현재 작업공간보다 뒤입니다. 증감과 신규·종료는 ‘
                {compare.name} → {data.workspace.name}’ 기준으로 계산합니다.
              </Notice>
            </div>
          )}
          <div className="tableWrap">
            <table className="table">
              <thead>
                <tr>
                  <th className="left">구분</th>
                  <th className="num">비교: {compare.name}</th>
                  <th className="num">현재: {data.workspace.name}</th>
                  <th className="num">증감</th>
                  <th className="num">증감률</th>
                </tr>
              </thead>
              <tbody>
                {lines.map((l) => (
                  <tr key={l.label}>
                    <td className="left">{l.label}</td>
                    <td className="num">{won(l.before)}</td>
                    <td className="num">{won(l.after)}</td>
                    <td className="num">
                      <Delta n={l.after - l.before} />
                    </td>
                    <td className="num">{percent(l.before, l.after)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </Card>
  )
}

const STATUS_TONE = {
  BOTH: 'tag--plain',
  CURRENT_ONLY: 'tag--voucher',
  PREVIOUS_ONLY: 'tag--warn',
  CHECK: 'tag--bad',
}

function DeptCard({ data }: { data: DashCompare }) {
  const [search, setSearch] = useState('')
  const [changedOnly, setChangedOnly] = useState(false)
  const [sort, setSort] = useState<DashSort>('DEFAULT')
  const [activeId, setActiveId] = useState<number | null>(null)
  const [open, setOpen] = useState<DashDeptRow | null>(null)

  const compare = data.compare!
  const rows = viewRows(data.rows, { search, changedOnly, sort })
  const filtered = search.trim() !== '' || changedOnly
  const checks = data.rows.filter((r) => r.status === 'CHECK').length

  const columns: Column<DashDeptRow>[] = [
    { key: 'label', head: '부서·반', align: 'left', render: (r) => r.label },
    {
      key: 'status',
      head: '상태',
      render: (r) => <span className={`tag ${STATUS_TONE[r.status]}`}>{statusLabel(r.status)}</span>,
    },
    {
      key: 'previous',
      head: compare.name,
      align: 'num',
      render: (r) =>
        r.status === 'CHECK' && r.previousDepartmentId === null ? '—' : won(r.previousCount),
    },
    {
      key: 'current',
      head: data.workspace.name,
      align: 'num',
      render: (r) =>
        r.status === 'CHECK' && r.currentDepartmentId === null ? '—' : won(r.currentCount),
    },
    { key: 'delta', head: '증감', align: 'num', render: (r) => <Delta n={rowDelta(r)} /> },
    { key: 'new', head: '신규', align: 'num', render: (r) => (r.newCount === null ? '—' : won(r.newCount)) },
    { key: 'ended', head: '종료', align: 'num', render: (r) => (r.endedCount === null ? '—' : won(r.endedCount)) },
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
    <Card title="부서·반별 수강생 변동" flush>
      <div style={{ padding: '12px 14px' }}>
        <div className="toolbar">
          <Search value={search} onValue={setSearch} placeholder="부서명 검색" width={200} />
          <Select
            aria-label="정렬"
            value={sort}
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
              checked={changedOnly}
              onChange={(e) => setChangedOnly(e.target.checked)}
            />
            변동 있는 부서만 보기
          </label>
        </div>
        <div className="toolbar__note">
          부서 행을 더블클릭하면 수강생 변동 상세내역을 확인할 수 있습니다. 신규는 {compare.name}에
          없다가 {data.workspace.name}에 그 부서를 듣는 학생, 종료는 그 반대입니다.
        </div>
        {checks > 0 && (
          <div className="toolbar__note">
            ‘확인 필요’ {checks}개 — 표시 이름이 같은 부서가 여럿이거나 부서명·반명을 다르게 나누어
            적어 같은 부서인지 알 수 없습니다. 비교하지 않고 각 작업공간의 인원만 보여 줍니다.
          </div>
        )}
      </div>
      <DataTable
        rows={rows}
        columns={columns}
        getId={rowId}
        activeId={activeId}
        onRowClick={(r) => setActiveId(rowId(r))}
        onRowDoubleClick={setOpen}
        maxHeight={520}
        empty={filtered ? '조건에 맞는 부서가 없습니다.' : '부서가 없습니다.'}
        foot={
          <div>
            {filtered && (
              <SumLine
                title={`표시 부서 합계 (${rows.length}/${data.rows.length}개 부서)`}
                sum={sumRows(rows)}
              />
            )}
            <SumLine title={`전체 합계 (${data.rows.length}개 부서)`} sum={sumRows(data.rows)} />
            <div className="hint">
              부서별 인원의 합계는 수강 건수입니다. 여러 부서를 듣는 학생은 부서마다 세므로 실수강
              학생 수와 다릅니다.
              {checks > 0 && ' 신규·종료 합계에는 ‘확인 필요’ 부서가 들어 있지 않습니다.'}
            </div>
          </div>
        }
      />
      {open && (
        <DeptChangeModal
          workspaceId={data.workspace.id}
          compareId={compare.id}
          row={open}
          onClose={() => setOpen(null)}
        />
      )}
    </Card>
  )
}

function SumLine({ title, sum }: { title: string; sum: DashSum }) {
  return (
    <div style={{ lineHeight: 1.8 }}>
      <b>{title}</b> · 이전 <b>{won(sum.previous)}</b>건 · 현재 <b>{won(sum.current)}</b>건 · 증감{' '}
      <Delta n={sum.current - sum.previous} /> · 신규 {won(sum.joined)} · 종료 {won(sum.ended)}
    </div>
  )
}
