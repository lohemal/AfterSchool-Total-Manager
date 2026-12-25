/** 처음 시작하기 — 지금 어디까지 준비되었는지와 다음에 할 일을 보여 준다. */

import { useQuery } from '@tanstack/react-query'
import { Link } from 'react-router-dom'

import { Card, Notice } from '@/components/ui'
import { api } from '@/ipc/api'
import type { SettleState } from '@/ipc/types'
import { useApp } from '@/lib/useApp'

export function StartPage() {
  const app = useApp()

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
    queryKey: ['departments', app.workspaceId, ''],
    queryFn: () => api.departmentList(app.workspaceId!),
    enabled: app.workspaceId !== null,
  })
  const enrollments = useQuery({
    queryKey: ['enrollments', app.workspaceId, { status: 'ACTIVE' }],
    queryFn: () => api.enrollmentList(app.workspaceId!, { status: 'ACTIVE' }),
    enabled: app.workspaceId !== null,
  })
  const settle = useQuery({
    queryKey: ['settle-status', app.workspaceId],
    queryFn: () => api.settlementStatus(app.workspaceId!),
    enabled: app.workspaceId !== null,
  })

  const settleState: SettleState | undefined =
    app.workspaceId === null ? 'NONE' : settle.data?.state

  const steps: {
    done: boolean
    label: string
    to: string
    hint: string
    more?: { to: string; label: string }
    state?: SettleState
  }[] = [
    {
      done: app.workspaces.length > 0,
      label: '작업공간 만들기',
      to: '/workspaces',
      hint: '월별·분기별·기수별 등 학교 운영 단위에 맞게 작업공간을 설정합니다.',
    },
    {
      done: (students.data?.length ?? 0) > 0,
      label: '전교생 학생정보 등록',
      to: '/students',
      hint: '학년도에 한 번 등록하면 해당 학년도의 모든 작업공간에서 함께 사용합니다.',
    },
    {
      done: (voucher.data?.rows.length ?? 0) + (free.data?.rows.length ?? 0) > 0,
      label: '지원대상자 등록',
      to: '/eligibility',
      hint: '방과후 이용권 및 자유수강권 대상 학생과 지원금 정책을 설정합니다.',
      more: { to: '/policy', label: '학년도 지원금 설정' },
    },
    {
      done: (departments.data?.length ?? 0) > 0,
      label: '부서정보와 수강료 설정',
      to: '/departments',
      hint: '부서별 수업 방식과 강사료·수용비·교재비·재료비를 설정합니다.',
    },
    {
      done: (enrollments.data?.length ?? 0) > 0,
      label: '수강생 등록',
      to: '/roster',
      hint: 'Excel 업로드 또는 직접 입력으로 수강생을 등록합니다.',
    },
    {
      done: settleState === 'FRESH',
      label: '정산 데이터 생성',
      to: '/settlement',
      hint: '수익자 부담금과 지원금 배분을 계산합니다.',
      state: settleState,
    },
  ]

  return (
    <div className="page">
      <div className="page__head">
        <div>
          <h1 className="page__title">처음 시작하기</h1>
          <p className="page__desc">
            {app.year?.name}
            {app.workspace ? ` · ${app.workspace.name} (${app.workspace.startDate} ~ ${app.workspace.endDate})` : ''}
          </p>
        </div>
      </div>

      <Notice>
        학교의 운영 방식에 맞게 작업공간과 기본 자료를 등록하세요. 아래 순서대로 설정하면 수강 관리와
        정산 업무를 시작할 수 있습니다. 각 항목을 클릭하면 해당 메뉴로 이동합니다.
      </Notice>

      <Card title="준비 순서">
        <ol style={{ margin: 0, paddingLeft: 20 }}>
          {steps.map((s) => (
            <li key={s.to} style={{ padding: '7px 0' }}>
              <span
                role="img"
                aria-label={s.done ? '완료' : '미완료'}
                style={{
                  color: s.done ? 'var(--teal-600)' : 'var(--gray-400)',
                  fontWeight: 700,
                  marginRight: 6,
                }}
              >
                {s.done ? '✓' : '○'}
              </span>
              <Link to={s.to} style={{ color: 'var(--navy-600)', fontWeight: 600 }}>
                {s.label}
              </Link>
              {s.state && <SettleTag state={s.state} />}
              <div className="hint" style={{ marginLeft: 20 }}>
                {s.hint}
                {s.more && (
                  <>
                    {' '}
                    <Link to={s.more.to} style={{ color: 'var(--navy-600)', fontWeight: 600 }}>
                      {s.more.label}
                    </Link>
                  </>
                )}
              </div>
            </li>
          ))}
        </ol>
      </Card>
    </div>
  )
}

function SettleTag({ state }: { state: SettleState }) {
  const [tone, text] =
    state === 'FRESH'
      ? ['tag--free', '완료']
      : state === 'NONE'
        ? ['tag--plain', '미생성']
        : ['tag--warn', '재정산 필요']
  return (
    <span className={`tag ${tone}`} style={{ marginLeft: 8 }}>
      {text}
    </span>
  )
}
