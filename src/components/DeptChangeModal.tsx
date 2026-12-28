/** 부서 한 줄의 수강생 변동 명단과 기간별 이력. 숫자는 비교표와 같은 계산에서 나온다. */

import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { Modal } from '@/components/Modal'
import { TrendLine } from '@/components/TrendLine'
import { Button, Notice, Tabs } from '@/components/ui'
import { api, errorMessage } from '@/ipc/api'
import type { DashDeptDetail, DashDeptRow, DashStudent } from '@/ipc/types'
import { PATTERNS, shortLabels } from '@/lib/dashboard'
import { won } from '@/lib/format'

const TABS = [
  { key: 'change', label: '변동 상세' },
  { key: 'history', label: '기간별 수강 이력' },
] as const

export function DeptChangeModal({
  workspaceId,
  compareIds,
  row,
  onClose,
}: {
  workspaceId: number
  compareIds: number[]
  row: DashDeptRow
  onClose: () => void
}) {
  const [tab, setTab] = useState<'change' | 'history'>('change')
  const detail = useQuery({
    queryKey: ['dashboard-dept-detail', workspaceId, compareIds, row.key],
    queryFn: () => api.dashboardDeptDetail(workspaceId, compareIds, row.key),
    // 예전에 열어 둔 명단이 잠깐이라도 보이지 않게 닫으면 버린다.
    gcTime: 0,
  })
  const d = detail.data
  const compared = d !== undefined && d.periods.length > 1 && d.row.status !== 'CHECK'

  return (
    <Modal
      wide
      title={compared ? `${row.label} 수강생 변동 상세` : `${row.label} 수강생`}
      onClose={onClose}
      footer={<Button onClick={onClose}>닫기</Button>}
    >
      {detail.isError && <Notice tone="bad">{errorMessage(detail.error)}</Notice>}
      {detail.isLoading && <span className="spin" />}
      {d && !compared && <Alone d={d} />}
      {d && compared && (
        <>
          <TrendLine
            labels={shortLabels(d.periods.map((p) => p.label))}
            names={d.periods.map((p) => p.label)}
            counts={d.row.counts}
          />
          <Tabs tabs={TABS} value={tab} onChange={setTab} />
          {tab === 'change' ? <Change d={d} /> : <History d={d} />}
        </>
      )}
    </Modal>
  )
}

/** 견주지 않은 부서 — 명단만 */
function Alone({ d }: { d: DashDeptDetail }) {
  const at = d.row.counts.findIndex((n) => n !== null)
  return (
    <>
      {d.row.status === 'CHECK' && (
        <Notice tone="warn">
          같은 부서인지 알 수 없어 비교하지 않았습니다. 작업공간마다 부서명과 반명을 같게 적으면 비교할
          수 있습니다.
        </Notice>
      )}
      <Roster title={`${d.periods[at].label} 수강생`} rows={d.roster} />
    </>
  )
}

function Change({ d }: { d: DashDeptDetail }) {
  const [first, last] = [d.periods[0], d.periods[d.periods.length - 1]]
  // 최초·현재에는 모두 듣지만 가운데에 쉰 학생 — 여기서는 '계속'으로만 보인다
  const paused = d.history.filter(
    (h) => h.pattern === 'RESUMED' && h.attended[0] && h.attended[h.attended.length - 1],
  ).length
  const only = d.history.length - d.keptStudents.length - d.newStudents.length - d.endedStudents.length

  return (
    <>
      <div style={{ fontWeight: 600, marginBottom: 10 }}>
        {first.label} → {last.label}
      </div>
      <div className="stat" style={{ marginBottom: 14 }}>
        <Count label="이전 수강" n={d.row.counts[0] ?? 0} />
        <Count label="현재 수강" n={d.row.counts[d.row.counts.length - 1] ?? 0} />
        <Count label="계속 수강" n={d.keptStudents.length} />
        <Count label="신규 수강" n={d.newStudents.length} />
        <Count label="수강 종료" n={d.endedStudents.length} />
      </div>
      {d.row.counts[0] === null && <Notice>{first.label}에는 이 부서가 없습니다.</Notice>}
      {d.row.counts[d.row.counts.length - 1] === null && (
        <Notice>{last.label}에는 이 부서가 없습니다.</Notice>
      )}
      {(paused > 0 || only > 0) && (
        <Notice>
          {[
            paused > 0 && `계속 수강생 가운데 중간에 쉰 학생이 ${won(paused)}명`,
            only > 0 && `중간 기간에만 수강한 학생이 ${won(only)}명`,
          ]
            .filter(Boolean)
            .join(', ')}{' '}
          있습니다. ‘기간별 수강 이력’에서 확인하세요.
        </Notice>
      )}
      <Roster title="신규 수강생" rows={d.newStudents} />
      <Roster title="수강 종료 학생" rows={d.endedStudents} />
      <details>
        <summary style={{ cursor: 'pointer', fontWeight: 600, padding: '6px 0' }}>
          계속 수강생 ({won(d.keptStudents.length)}명)
        </summary>
        <RosterTable rows={d.keptStudents} />
      </details>
      <div className="hint" style={{ marginTop: 10 }}>
        위 두 작업공간만 견준 결과입니다. 신규는 이 부서를 새로 듣는 학생이고 전입을 뜻하지 않습니다.
        종료는 현재 작업공간에서 이 부서를 듣지 않는다는 뜻이며 취소 처리를 뜻하지 않습니다.
      </div>
    </>
  )
}

const PATTERN_TONE = {
  ALL: 'tag--plain',
  NEW: 'tag--free',
  ENDED: 'tag--bad',
  RESUMED: 'tag--warn',
  MIDDLE: 'tag--voucher',
}

function History({ d }: { d: DashDeptDetail }) {
  const heads = shortLabels(d.periods.map((p) => p.label))
  const kinds = PATTERNS.map((p) => ({
    ...p,
    n: d.history.filter((h) => h.pattern === p.value).length,
  })).filter((p) => p.n > 0)
  const label = Object.fromEntries(PATTERNS.map((p) => [p.value, p.label]))

  if (d.history.length === 0) return <div className="hint">수강한 학생이 없습니다.</div>
  return (
    <>
      <div style={{ fontWeight: 600, marginBottom: 8 }}>
        한 번이라도 수강한 학생 {won(d.history.length)}명
        <span className="hint" style={{ fontWeight: 400 }}>
          {' '}
          · {kinds.map((k) => `${k.label} ${won(k.n)}`).join(' · ')}
        </span>
      </div>
      <div className="tableWrap histTable" style={{ maxHeight: 360 }}>
        <table className="table">
          <thead>
            <tr>
              <th>학년</th>
              <th>반</th>
              <th>번호</th>
              <th>이름</th>
              {heads.map((h, i) => (
                <th key={d.periods[i].id} title={d.periods[i].label}>
                  {h}
                </th>
              ))}
              <th>유형</th>
            </tr>
          </thead>
          <tbody>
            {d.history.map((h) => (
              <tr key={h.student.id}>
                <td>{h.student.grade}</td>
                <td>{h.student.classNo}</td>
                <td>{h.student.studentNo}</td>
                <td title={h.student.name}>{h.student.name}</td>
                {h.attended.map((on, i) => (
                  <td key={d.periods[i].id} className={on ? undefined : 'muted'}>
                    {on ? 'O' : '—'}
                  </td>
                ))}
                <td>
                  <span className={`tag ${PATTERN_TONE[h.pattern]}`}>{label[h.pattern]}</span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="hint" style={{ marginTop: 10 }}>
        O는 수강, —는 수강하지 않음입니다. 비교하려고 고른 작업공간만 보고 정한 유형입니다. 듣다가 쉰 뒤
        다시 들은 학생은 지금 수강 여부와 상관없이 ‘중단 후 재수강’입니다.
      </div>
    </>
  )
}

function Count({ label, n }: { label: string; n: number }) {
  return (
    <div className="stat__item" style={{ flexBasis: 90 }}>
      <div className="stat__label">{label}</div>
      <div className="stat__value">{won(n)}명</div>
    </div>
  )
}

function Roster({ title, rows }: { title: string; rows: DashStudent[] }) {
  return (
    <section style={{ marginBottom: 14 }}>
      <div style={{ fontWeight: 600, padding: '6px 0' }}>
        {title} ({won(rows.length)}명)
      </div>
      <RosterTable rows={rows} />
    </section>
  )
}

function RosterTable({ rows }: { rows: DashStudent[] }) {
  if (rows.length === 0) return <div className="hint">해당하는 학생이 없습니다.</div>
  return (
    <div className="tableWrap" style={{ maxHeight: 260 }}>
      <table className="table">
        <thead>
          <tr>
            <th>학년</th>
            <th>반</th>
            <th>번호</th>
            <th>이름</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((s) => (
            <tr key={s.id}>
              <td>{s.grade}</td>
              <td>{s.classNo}</td>
              <td>{s.studentNo}</td>
              <td>{s.name}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
