/**
 * 수강 관리 › 수강 변동 안내 (v0.1.16).
 *
 * 운영 중 실제로 일어난 추가·취소를 모아 강사에게 알릴 문자를 만들고, 알렸는지를
 * 사람이 표시한다. 금액과는 무관하다 — 그쪽은 [추가징수·환불 관리]가 맡는다.
 */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useMemo, useState } from 'react'
import { useLocation, useNavigate } from 'react-router-dom'

import { cmp, DataTable, type Column } from '@/components/DataTable'
import { NoticeComposeModal } from '@/components/NoticeCompose'
import { DEFAULT_PAGE_SIZE, Pager } from '@/components/Pager'
import { useToast } from '@/components/Toast'
import { Button, Card, Empty, Field, Input, Notice, Search, Select } from '@/components/ui'
import { api, errorMessage } from '@/ipc/api'
import type { NoticeRow, NoticeStatus } from '@/ipc/types'
import { useFeature } from '@/lib/feature'
import { filterNotices, NOTICE_KIND, NOTICE_STATUS, type NoticeFilter } from '@/lib/notice'
import { applySort, type SortSpec } from '@/lib/sortSpec'
import { useApp } from '@/lib/useApp'

const START: NoticeFilter = {
  status: 'PENDING',
  kind: '',
  from: '',
  to: '',
  departmentId: '',
  grade: '',
  query: '',
}

const TONE: Record<NoticeStatus, string> = {
  PENDING: 'tag--bad',
  DONE: 'tag--free',
  SKIP: 'tag--plain',
  HELD: 'tag--warn',
}

const COLUMNS: Column<NoticeRow>[] = [
  { key: 'at', head: '발생일', width: 130, sort: cmp.text((r) => r.at), render: (r) => r.at.slice(0, 16) },
  {
    key: 'kind',
    head: '구분',
    width: 64,
    sort: cmp.text((r) => r.kind),
    render: (r) => (
      <span className={`tag ${r.kind === 'ADD' ? 'tag--voucher' : 'tag--plain'}`}>
        {NOTICE_KIND[r.kind]}
      </span>
    ),
  },
  { key: 'dept', head: '부서·반', align: 'left', sort: cmp.text((r) => r.deptLabel), render: (r) => r.deptLabel },
  { key: 'grade', head: '학년', width: 54, sort: cmp.num((r) => r.grade), render: (r) => r.grade },
  { key: 'classNo', head: '반', width: 54, sort: cmp.classNo((r) => r.classNo), render: (r) => r.classNo },
  { key: 'studentNo', head: '번호', width: 54, sort: cmp.num((r) => r.studentNo), render: (r) => r.studentNo },
  { key: 'name', head: '학생명', width: 96, sort: cmp.text((r) => r.name), render: (r) => r.name },
  {
    key: 'status',
    head: '안내 상태',
    width: 170,
    sort: cmp.text((r) => r.status),
    render: (r) => (
      <>
        <span className={`tag ${TONE[r.status]}`}>{NOTICE_STATUS[r.status]}</span>
        {r.changed && (
          <span
            className="tag tag--warn"
            style={{ marginLeft: 4 }}
            title="이 기록 뒤에 다시 추가·취소되었거나 지금 수강 상태와 맞지 않습니다"
          >
            변경됨
          </span>
        )}
      </>
    ),
  },
  {
    key: 'doneAt',
    head: '완료 처리한 시각',
    width: 130,
    sort: cmp.text((r) => r.doneAt ?? ''),
    render: (r) => r.doneAt?.slice(0, 16) ?? <span className="muted">—</span>,
  },
]
const COMPARE = Object.fromEntries(COLUMNS.map((c) => [c.key, c.sort!]))
// 여러 쪽을 통째로 정렬해야 하므로 표에는 비교기를 넘기지 않고 누르기만 맡긴다
const HEADS = COLUMNS.map((c) => ({ ...c, sort: undefined, sortable: true }))

export function NoticePage() {
  const feature = useFeature('enrollNotice')
  const app = useApp()
  const navigate = useNavigate()

  let body = null
  if (feature.ready && !feature.on) {
    body = (
      <Card>
        <Empty title="수강 변동 안내를 숨겨 두었습니다">
          기존 안내 기록과 기본 문구는 그대로 있습니다. 다시 쓰려면 [시스템 설정 › 일반 설정]에서
          켜 주세요.
          <div style={{ marginTop: 10 }}>
            <Button onClick={() => navigate('/system')}>시스템 설정으로</Button>
          </div>
        </Empty>
      </Card>
    )
  } else if (feature.on && app.workspaceId === null) {
    body = (
      <Card>
        <Empty title="작업공간이 없습니다">[작업공간]에서 먼저 하나 만들어 주세요.</Empty>
      </Card>
    )
  } else if (feature.on) {
    // 작업공간을 바꾸면 고른 줄과 필터를 처음부터 — 다른 기간의 줄이 골라진 채 남지 않게
    body = <NoticeBoard key={app.workspaceId} wsId={app.workspaceId!} />
  }

  return (
    <div className="page">
      <div className="page__head">
        <div>
          <h1 className="page__title">수강 변동 안내</h1>
          <p className="page__desc">
            {app.workspace && (
              <>
                <b>{app.workspace.name}</b> —{' '}
              </>
            )}
            운영 중 추가·취소된 학생을 강사에게 알리고, 알렸는지 표시합니다.
          </p>
        </div>
      </div>
      {body}
    </div>
  )
}

function NoticeBoard({ wsId }: { wsId: number }) {
  const app = useApp()
  const toast = useToast()
  const qc = useQueryClient()
  const navigate = useNavigate()
  const location = useLocation()

  const [filter, setFilter] = useState<NoticeFilter>(START)
  const [sort, setSort] = useState<SortSpec[]>([])
  const [page, setPage] = useState(1)
  const [pageSize, setPageSize] = useState(DEFAULT_PAGE_SIZE)
  const [marked, setSelected] = useState<number[]>([])
  const [composing, setComposing] = useState<number[] | null>(null)

  // 다른 화면에서 [안내 문자 작성]을 누르고 온 경우. 한 번만 연다
  useEffect(() => {
    const ids = (location.state as { compose?: number[] } | null)?.compose
    if (!ids) return
    setComposing(ids)
    navigate('/notices', { replace: true, state: null })
  }, [location.state, navigate])

  const q = useQuery({ queryKey: ['notices', wsId], queryFn: () => api.noticeList(wsId) })
  const all = useMemo(() => q.data?.rows ?? [], [q.data])
  const count = (s: NoticeStatus) => all.filter((r) => r.status === s).length
  const held = count('HELD')

  const shown = useMemo(
    () => applySort(filterNotices(all, filter), sort, COMPARE, (a, b) => b.id - a.id),
    [all, filter, sort],
  )
  // 문자 창에서 완료해 목록에서 빠진 줄이 다음 처리에 딸려 가지 않게, 보이는 줄만 고른 것으로 본다
  const pageCount = Math.max(1, Math.ceil(shown.length / pageSize))
  const at = Math.min(page, pageCount)
  const rows = shown.slice((at - 1) * pageSize, at * pageSize)
  const selected = marked.filter((id) => rows.some((r) => r.id === id))

  const departments = useMemo(
    () =>
      [...new Map(all.map((r) => [r.departmentId, r.deptLabel]))].sort((a, b) =>
        a[1].localeCompare(b[1], 'ko'),
      ),
    [all],
  )
  const grades = useMemo(() => [...new Set(all.map((r) => r.grade))].sort((a, b) => a - b), [all])

  // 보이지 않는 줄이 골라진 채로 처리되지 않게, 보는 범위가 바뀌면 선택을 푼다
  const reset = () => {
    setPage(1)
    setSelected([])
  }
  const change = (next: Partial<NoticeFilter>) => {
    setFilter({ ...filter, ...next })
    reset()
  }

  const setStatus = useMutation({
    mutationFn: (status: 'PENDING' | 'DONE' | 'SKIP') => api.noticeSetStatus(selected, status),
    onSuccess: (n, status) => {
      toast.ok(`${n}건을 '${NOTICE_STATUS[status]}'(으)로 바꿨습니다.`)
      setSelected([])
      void qc.invalidateQueries({ queryKey: ['notices'] })
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })
  const picked = all.filter((r) => selected.includes(r.id))
  const canSet = (s: NoticeStatus) => picked.some((r) => r.status !== s) && !setStatus.isPending

  return (
    <>
      {q.isError && <Notice tone="bad">{errorMessage(q.error)}</Notice>}
      {held > 0 && (
        <Notice
          tone="warn"
          actions={
            <Button small onClick={() => change({ ...START, status: 'HELD' })}>
              보기
            </Button>
          }
        >
          이 기능을 숨긴 동안 생긴 변동이 <b>{held}건</b> 있습니다. 미안내 건수에는 넣지
          않았습니다. 확인한 뒤 미안내·완료·안내 불필요 가운데 하나로 바꿔 주세요.
        </Notice>
      )}
      {(q.data?.others ?? []).length > 0 && (
        <Notice tone="info">
          다른 작업공간에도 미안내가 있습니다 —{' '}
          {q.data!.others.map((o, i) => (
            <span key={o.workspaceId}>
              {i > 0 && ' · '}
              <button
                type="button"
                className="linkBtn"
                title="이 작업공간으로 바꿉니다"
                onClick={() => app.setWorkspace(o.workspaceId)}
              >
                {o.name} {o.pending}건
              </button>
            </span>
          ))}
        </Notice>
      )}

      <Card>
        <div className="stat">
          {(
            [
              ['전체 변동', all.length, undefined],
              ['미안내', count('PENDING'), 'var(--red-600)'],
              ['안내 완료', count('DONE'), undefined],
            ] as const
          ).map(([label, n, color]) => (
            <div key={label} className="stat__item">
              <div className="stat__label">{label}</div>
              <div className="stat__value" style={{ color: n > 0 ? color : undefined }}>
                {n.toLocaleString('ko-KR')}
              </div>
            </div>
          ))}
        </div>
      </Card>

      <Card
        flush
        title="변동 목록"
        actions={
          <>
            <Button
              small
              variant="primary"
              disabled={selected.length === 0}
              onClick={() => setComposing(selected)}
            >
              안내 문자 작성
            </Button>
            <Button small disabled={!canSet('DONE')} onClick={() => setStatus.mutate('DONE')}>
              안내 완료 처리
            </Button>
            <Button small disabled={!canSet('PENDING')} onClick={() => setStatus.mutate('PENDING')}>
              미안내로 되돌리기
            </Button>
            <Button small disabled={!canSet('SKIP')} onClick={() => setStatus.mutate('SKIP')}>
              안내 불필요
            </Button>
          </>
        }
      >
        <div style={{ padding: 12 }}>
          <div className="toolbar">
            <Field label="안내 상태">
              <Select
                value={filter.status}
                onChange={(e) => change({ status: e.target.value as NoticeFilter['status'] })}
                style={{ width: 132 }}
              >
                <option value="">전체</option>
                {(Object.keys(NOTICE_STATUS) as NoticeStatus[]).map((s) => (
                  <option key={s} value={s}>
                    {NOTICE_STATUS[s]}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="구분">
              <Select
                value={filter.kind}
                onChange={(e) => change({ kind: e.target.value as NoticeFilter['kind'] })}
                style={{ width: 88 }}
              >
                <option value="">전체</option>
                <option value="ADD">추가</option>
                <option value="CANCEL">취소</option>
              </Select>
            </Field>
            <Field label="발생일부터">
              <Input
                type="date"
                value={filter.from}
                onChange={(e) => change({ from: e.target.value })}
              />
            </Field>
            <Field label="까지">
              <Input type="date" value={filter.to} onChange={(e) => change({ to: e.target.value })} />
            </Field>
            <Field label="부서">
              <Select
                value={filter.departmentId}
                onChange={(e) => change({ departmentId: e.target.value })}
                style={{ width: 160 }}
              >
                <option value="">전체</option>
                {departments.map(([id, label]) => (
                  <option key={id} value={id}>
                    {label}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="학년">
              <Select
                value={filter.grade}
                onChange={(e) => change({ grade: e.target.value })}
                style={{ width: 88 }}
              >
                <option value="">전체</option>
                {grades.map((g) => (
                  <option key={g} value={g}>
                    {g}학년
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="학생명">
              <Search value={filter.query} onValue={(query) => change({ query })} width={140} />
            </Field>
            <Button onClick={() => change(START)}>초기화</Button>
          </div>
        </div>

        <div className="toolbar__note">
          줄을 두 번 누르면 그 학생의 문자를 씁니다. 여러 줄을 골라 한꺼번에 쓰거나 처리할 수도
          있습니다. 문자를 복사해도 상태는 바뀌지 않으며, 완료 일시는 문자를 보낸 시각이 아니라{' '}
          <b>완료 처리한 시각</b>입니다.
        </div>

        <DataTable
          rows={rows}
          columns={HEADS}
          getId={(r) => r.id}
          selected={selected}
          onSelected={setSelected}
          onRowClick={(r) => setSelected([r.id])}
          onRowDoubleClick={(r) => setComposing([r.id])}
          sort={sort}
          onSort={(next, message) => {
            if (message) return toast.warn(message)
            setSort(next)
            reset()
          }}
          empty={
            q.isLoading
              ? '불러오는 중…'
              : all.length === 0
                ? '아직 수강 변동이 없습니다. 수강생 명단에서 학생을 추가하거나 취소하면 여기에 올라옵니다.'
                : filter.status === 'PENDING'
                  ? '조건에 맞는 미안내 변동이 없습니다. 지난 기록은 안내 상태를 [전체]로 바꿔 확인하세요.'
                  : '조건에 맞는 변동이 없습니다.'
          }
        />
        <div style={{ padding: '0 12px 12px' }}>
          <Pager
            page={at}
            pageCount={pageCount}
            total={shown.length}
            pageSize={pageSize}
            onPage={(p) => {
              setPage(p)
              setSelected([])
            }}
            onPageSize={(n) => {
              setPageSize(n)
              reset()
            }}
          />
        </div>
      </Card>

      {composing && <NoticeComposeModal ids={composing} onClose={() => setComposing(null)} />}
    </>
  )
}
