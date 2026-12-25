/** 부서 한 줄의 수강생 변동 명단. 숫자는 비교표와 같은 계산에서 나온다. */

import { useQuery } from '@tanstack/react-query'

import { Modal } from '@/components/Modal'
import { Button, Notice } from '@/components/ui'
import { api, errorMessage } from '@/ipc/api'
import type { DashDeptRow, DashStudent } from '@/ipc/types'
import { won } from '@/lib/format'

export function DeptChangeModal({
  workspaceId,
  compareId,
  row,
  onClose,
}: {
  workspaceId: number
  compareId: number
  row: DashDeptRow
  onClose: () => void
}) {
  const detail = useQuery({
    queryKey: [
      'dashboard-dept-detail',
      workspaceId,
      compareId,
      row.previousDepartmentId,
      row.currentDepartmentId,
    ],
    queryFn: () =>
      api.dashboardDeptDetail(
        workspaceId,
        compareId,
        row.previousDepartmentId,
        row.currentDepartmentId,
      ),
    // 예전에 열어 둔 명단이 잠깐이라도 보이지 않게 닫으면 버린다.
    gcTime: 0,
  })
  const d = detail.data

  return (
    <Modal
      wide
      title={`${row.label} 수강생 변동 상세`}
      onClose={onClose}
      footer={<Button onClick={onClose}>닫기</Button>}
    >
      {detail.isError && <Notice tone="bad">{errorMessage(detail.error)}</Notice>}
      {detail.isLoading && <span className="spin" />}
      {d && (
        <>
          <div style={{ fontWeight: 600, marginBottom: 10 }}>
            {d.compare.name} → {d.workspace.name}
          </div>
          {d.row.status === 'CHECK' ? (
            <>
              <Notice tone="warn">
                같은 부서인지 알 수 없어 비교하지 않았습니다. 두 작업공간의 부서명과 반명을 같게 적으면
                비교할 수 있습니다.
              </Notice>
              <Roster
                title={`${d.row.currentDepartmentId === null ? d.compare.name : d.workspace.name} 수강생`}
                rows={d.unmatchedStudents}
              />
            </>
          ) : (
            <>
              <div className="stat" style={{ marginBottom: 14 }}>
                <Count label="이전 수강" n={d.row.previousCount} />
                <Count label="현재 수강" n={d.row.currentCount} />
                <Count label="계속 수강" n={d.keptStudents.length} />
                <Count label="신규 수강" n={d.newStudents.length} />
                <Count label="수강 종료" n={d.endedStudents.length} />
              </div>
              {d.row.status === 'CURRENT_ONLY' && (
                <Notice>{d.compare.name}에는 이 부서가 없습니다.</Notice>
              )}
              {d.row.status === 'PREVIOUS_ONLY' && (
                <Notice>{d.workspace.name}에는 이 부서가 없습니다.</Notice>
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
                신규는 이 부서를 새로 듣는 학생이고 전입을 뜻하지 않습니다. 종료는 현재 작업공간에서 이
                부서를 듣지 않는다는 뜻이며 취소 처리를 뜻하지 않습니다.
              </div>
            </>
          )}
        </>
      )}
    </Modal>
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
