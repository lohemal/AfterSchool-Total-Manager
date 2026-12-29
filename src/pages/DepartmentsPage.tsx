/**
 * 부서정보 — 작업공간 소속. 수강료·강사·요일이 기간마다 다르기 때문이다.
 *
 * 여기 금액은 부서의 **기준** 수강료다. 이미 등록된 수강생의 금액을 자동으로
 * 덮어쓰지 않는다 (§42-3). 반영은 Phase 2의 [부서정보 반영]에서 사람이 누른다.
 */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'

import { ApplyFeesModal } from '@/components/ApplyFeesModal'
import { cmp, DataTable, type Column } from '@/components/DataTable'
import { DeptFeeExcel } from '@/components/DeptFeeExcel'
import { ExcelTools } from '@/components/ExcelTools'
import { FeeCalcModal } from '@/components/FeeCalcModal'
import { FeeRuleEditor } from '@/components/FeeRuleEditor'
import { FeeRuleImportModal } from '@/components/FeeRuleImportModal'
import { Confirm, Modal } from '@/components/Modal'
import { StudentFeesModal } from '@/components/StudentFeesModal'
import { useToast } from '@/components/Toast'
import { Button, Card, Empty, Field, Input, Notice, Search } from '@/components/ui'
import { api, errorMessage } from '@/ipc/api'
import type { Department, DepartmentInput, Fee, FeeSetting } from '@/ipc/types'
import { useFeature } from '@/lib/feature'
import { won } from '@/lib/format'
import { GRADES, gradeText, toggleGrade } from '@/lib/grades'
import type { SortSpec } from '@/lib/sortSpec'
import { useApp } from '@/lib/useApp'

export function DepartmentsPage() {
  const app = useApp()
  const qc = useQueryClient()
  const toast = useToast()
  const items = app.boot.costItems

  const [query, setQuery] = useState('')
  const [selected, setSelected] = useState<number[]>([])
  // 다중 정렬 (v0.1.6). 이 화면은 목록 전체를 들고 있으므로 화면에서 정렬한다.
  const [sort, setSort] = useState<SortSpec[]>([])
  const [editing, setEditing] = useState<Department | 'new' | null>(null)
  const [confirm, setConfirm] = useState<'some' | 'all' | null>(null)
  /** 학생별 금액 수정 팝업을 띄울 부서 */
  const [feesFor, setFeesFor] = useState<Department | null>(null)
  /** 부서금액 반영 팝업 — 부서 하나 또는 전체 */
  const [applyFor, setApplyFor] = useState<Department | 'all' | null>(null)

  /** 수강료 자동 계산 (v0.1.15) */
  const [calcOpen, setCalcOpen] = useState(false)
  const [importOpen, setImportOpen] = useState(false)
  /** 일괄 계산으로 기준금액이 바뀐 부서 — 수강생 금액 반영으로 이어 간다 */
  const [calcApplied, setCalcApplied] = useState<number[] | null>(null)

  const wsId = app.workspaceId

  // 기간·휴업일이 바뀌어 계산 결과가 기준금액과 달라진 부서를 알린다. 고치지는 않는다.
  const calc = useQuery({
    queryKey: ['fee-calc', wsId],
    queryFn: () => api.feeCalcPreview(wsId!),
    enabled: wsId !== null,
  })
  const staleCalc = (calc.data?.rows ?? []).filter((r) => r.problem === null && r.changed)

  const list = useQuery({
    queryKey: ['departments', wsId, query],
    queryFn: () => api.departmentList(wsId!, query.trim() || undefined),
    enabled: wsId !== null,
  })

  const remove = useMutation({
    mutationFn: (ids: number[]) => api.departmentDelete(ids),
    onSuccess: (n) => {
      toast.ok(`${n}개 부서를 지웠습니다.`)
      setSelected([])
      setConfirm(null)
      void qc.invalidateQueries()
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  const removeAll = useMutation({
    mutationFn: () => api.departmentDeleteAll(wsId!),
    onSuccess: (r) => {
      toast.ok(`부서 ${r.deleted}개를 지웠습니다. 삭제 전 자료는 ${r.backup} 에 있습니다.`)
      setSelected([])
      setConfirm(null)
      void qc.invalidateQueries()
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  if (wsId === null) {
    return (
      <div className="page">
        <div className="page__head">
          <div>
            <h1 className="page__title">부서정보</h1>
          </div>
        </div>
        <div className="card">
          <div className="card__body">
            <Empty title="작업공간이 없습니다">
              부서와 수강료는 기간마다 다르므로 작업공간에 속합니다.
              [작업공간]에서 먼저 하나 만들어 주세요.
            </Empty>
          </div>
        </div>
      </div>
    )
  }

  const feeOf = (d: Department, code: string) =>
    d.fees.find((f) => f.itemCode === code)?.amount ?? 0

  const columns: Column<Department>[] = [
    { key: 'name', head: '부서명', width: 130, sort: cmp.text((d) => d.name), render: (d) => d.name },
    {
      key: 'className',
      head: '반명',
      width: 80,
      // 반명도 학생 반과 같은 natural sort 를 쓴다 — 'A반 1, 2, 10' 이 'A반 1, 10, 2' 가 되지 않도록.
      sort: cmp.classNo((d) => d.className),
      render: (d) => d.className || <span className="muted">—</span>,
    },
    {
      key: 'teacher',
      head: '강사명',
      width: 90,
      sort: cmp.text((d) => d.teacher),
      render: (d) => d.teacher || <span className="muted">—</span>,
    },
    {
      key: 'days',
      head: '요일',
      width: 90,
      sort: cmp.days((d) => d.days),
      render: (d) => d.days || <span className="muted">—</span>,
    },
    {
      key: 'capacity',
      head: '정원',
      align: 'num',
      width: 70,
      // 미설정을 0 으로 정렬하면 '정원 0명인 반'처럼 보인다. 맨 뒤로 보낸다.
      sort: cmp.num((d) => d.capacity ?? Number.MAX_SAFE_INTEGER),
      render: (d) =>
        d.capacity === null ? <span className="muted">미설정</span> : `${d.capacity}명`,
    },
    {
      key: 'customSessions',
      head: '맞춤형',
      align: 'num',
      width: 80,
      sort: cmp.num((d) => d.customSessions),
      render: (d) =>
        d.customSessions > 0 ? `${d.customSessions}차시` : <span className="muted">—</span>,
    },
    {
      key: 'allowedGrades',
      head: '대상 학년',
      width: 110,
      // 띄엄띄엄한 학년도 그대로 — `1·2·4학년` 을 `1~4학년` 으로 줄이지 않는다.
      sort: cmp.text((d) => gradeText(d.allowedGrades)),
      render: (d) =>
        d.allowedGrades.length === 0 ? (
          <span className="muted">미설정</span>
        ) : (
          gradeText(d.allowedGrades)
        ),
    },
    ...items.map<Column<Department>>((it) => ({
      key: it.code,
      head: it.name,
      align: 'num' as const,
      width: 92,
      sort: cmp.num((d) => feeOf(d, it.code)),
      render: (d) => won(feeOf(d, it.code)),
    })),
    {
      key: 'total',
      head: '합계',
      align: 'num',
      width: 100,
      sort: cmp.num((d) => d.total),
      render: (d) => <b>{won(d.total)}</b>,
    },
    {
      key: 'count',
      head: '수강생',
      align: 'num',
      width: 74,
      sort: cmp.num((d) => d.enrollmentCount),
      render: (d) => won(d.enrollmentCount),
    },
  ]

  const one = selected.length === 1 ? list.data?.find((d) => d.id === selected[0]) : undefined

  return (
    <div className="page">
      <div className="page__head">
        <div>
          <h1 className="page__title">부서정보</h1>
          <p className="page__desc">
            <b>{app.workspace?.name}</b> 작업공간의 부서와 기준 수강료입니다.
          </p>
        </div>
        <div className="page__actions">
          <ExcelTools
            kind="departments"
            yearId={app.yearId}
            workspaceId={wsId}
            onDone={() => void qc.invalidateQueries()}
          />
        </div>
      </div>

      <Notice tone="info">
        여기 금액은 <b>기준</b> 수강료입니다. 이미 등록된 수강생의 금액은 자동으로 바뀌지
        않습니다 — 부서를 고른 뒤 <b>[학생별 수정]</b>으로 한 명씩 고치거나,{' '}
        <b>[부서금액 반영]</b>으로 무엇이 바뀌는지 확인한 뒤 반영합니다.
        <div className="hint" style={{ marginTop: 6 }}>
          여러 학생을 한꺼번에 고칠 때는 <b>[금액 수정 양식 받기]</b>로 지금 금액을 받아
          고친 뒤 <b>[금액 수정 파일 불러오기]</b>로 올립니다. 파일에 적은 학생만 바뀌고,
          반영 전에 무엇이 어떻게 바뀌는지 먼저 보여 줍니다.
        </div>
      </Notice>

      {staleCalc.length > 0 && (
        <Notice
          tone="warn"
          actions={
            <Button small variant="primary" onClick={() => setCalcOpen(true)}>
              수강료 일괄 계산
            </Button>
          }
        >
          수업 일정이나 단가로 계산한 금액이 지금 기준금액과 다른 부서가{' '}
          <b>{staleCalc.length}개</b> 있습니다: {staleCalc.map((r) => r.deptLabel).join(', ')}. 확인하고
          반영하기 전까지 금액은 그대로입니다.
        </Notice>
      )}

      <Card
        flush
        title="부서 목록"
        actions={
          <>
            <Button variant="primary" small onClick={() => setEditing('new')}>
              수기 추가
            </Button>
            <Button
              small
              disabled={!one}
              title="줄을 두 번 눌러도 수정창이 열립니다"
              onClick={() => one && setEditing(one)}
            >
              수정
            </Button>
            <Button
              small
              disabled={!one}
              title={one ? `${one.name} 수강생의 금액을 학생별로 고칩니다` : '부서를 먼저 고르세요'}
              onClick={() => one && setFeesFor(one)}
            >
              학생별 수정
            </Button>
            <DeptFeeExcel
              workspaceId={wsId!}
              dept={one}
              onDone={() => void qc.invalidateQueries()}
            />
            <Button
              small
              onClick={() => setApplyFor(one ?? 'all')}
              title={one ? `${one.name}의 기준금액을 수강생에게 반영합니다` : '모든 부서의 기준금액을 반영합니다'}
            >
              {one ? '이 부서 금액 반영' : '부서금액 반영'}
            </Button>
            <Button small variant="danger" disabled={selected.length === 0} onClick={() => setConfirm('some')}>
              선택 삭제
            </Button>
            <Button small variant="danger" onClick={() => setConfirm('all')}>
              전체 삭제
            </Button>
          </>
        }
      >
        <div style={{ padding: 12 }}>
          <div className="toolbar">
            <Field label="검색">
              <Search value={query} onValue={setQuery} placeholder="검색" />
            </Field>
            <Button onClick={() => setQuery('')}>초기화</Button>
            <span className="toolbar__spacer" />
            <Button
              onClick={() => setCalcOpen(true)}
              title="자동 계산을 쓰는 부서의 수강료를 지금 기간으로 셈해 보고, 고른 부서만 반영합니다"
            >
              수강료 일괄 계산
            </Button>
            <Button
              onClick={() => setImportOpen(true)}
              title="앞선 작업공간의 계산 방식 · 단가 · 차시를 가져옵니다. 금액은 바뀌지 않습니다"
            >
              이전 작업공간 설정 가져오기
            </Button>
          </div>
        </div>

        <div className="toolbar__note">
          줄을 두 번 누르면 <b>수정</b>창이 열립니다. 한 번 누르는 것은 선택입니다.
        </div>

        <div className="toolbar__note">
          열 제목을 누르면 정렬되고, 여러 열을 눌러 <b>최대 5개</b>까지 차례를 쌓을 수
          있습니다.
          {sort.length > 0 && (
            <>
              {' · '}
              <button type="button" className="linkBtn" onClick={() => setSort([])}>
                정렬 초기화
              </button>
            </>
          )}
        </div>

        <DataTable
          sort={sort}
          onSort={(next, message) => {
            if (message) toast.warn(message)
            else setSort(next)
          }}
          rows={list.data ?? []}
          columns={columns}
          getId={(d) => d.id}
          selected={selected}
          onSelected={setSelected}
          onRowClick={(d) => setSelected([d.id])}
          onRowDoubleClick={(d) => setEditing(d)}
          empty={list.isLoading ? '불러오는 중…' : '부서가 없습니다.'}
          foot={
            <>
              <span>
                모두 <b>{(list.data ?? []).length}</b>개 부서
              </span>
              <span className="toolbar__spacer" />
              {items.map((it) => (
                <span key={it.code}>
                  {it.name}{' '}
                  <b>
                    {won((list.data ?? []).reduce((s, d) => s + feeOf(d, it.code), 0))}
                  </b>
                </span>
              ))}
            </>
          }
        />
      </Card>

      {editing && (
        <DepartmentModal
          value={editing === 'new' ? null : editing}
          onClose={() => setEditing(null)}
          onSaved={(feesChanged, calculated) => {
            const dept = editing === 'new' ? null : editing
            setEditing(null)
            void qc.invalidateQueries()
            // 기준금액을 바꿨고, 그 때문에 수강중인 학생 금액과 차이가 생겼으면
            // 바로 [이 부서 금액 반영]을 연다 (v0.1.9). 거기서 '금액만 반영'과
            // '추가징수·환불 대상으로 등록'을 고른다. 차이가 없으면 열지 않는다.
            if (feesChanged && dept && wsId !== null) {
              void api.enrollmentFeeDiff(wsId, dept.id).then((d) => {
                if (d.rows.length === 0) return
                // 계산으로 바뀐 금액이면 일괄 계산과 똑같이 조정·환불이 있는 학생을 뺀다
                if (calculated) setCalcApplied([dept.id])
                else setApplyFor(dept)
              })
            }
          }}
        />
      )}

      {feesFor && (
        <StudentFeesModal
          department={feesFor}
          onClose={() => setFeesFor(null)}
          onSaved={() => {
            setFeesFor(null)
            void qc.invalidateQueries()
          }}
        />
      )}

      {applyFor && (
        <ApplyFeesModal
          department={applyFor === 'all' ? null : applyFor}
          onClose={() => setApplyFor(null)}
          onApplied={() => {
            setApplyFor(null)
            void qc.invalidateQueries()
          }}
        />
      )}

      {calcOpen && (
        <FeeCalcModal
          workspaceId={wsId}
          onClose={() => setCalcOpen(false)}
          onApplied={(ids, students) => {
            setCalcOpen(false)
            void qc.invalidateQueries()
            if (students && ids.length > 0) setCalcApplied(ids)
          }}
        />
      )}

      {importOpen && (
        <FeeRuleImportModal
          workspaceId={wsId}
          onClose={() => setImportOpen(false)}
          onDone={() => {
            setImportOpen(false)
            void qc.invalidateQueries()
            setCalcOpen(true) // 가져온 방법으로 바로 셈해 본다
          }}
        />
      )}

      {calcApplied && (
        <ApplyFeesModal
          // 한 부서면 기존처럼 차액 추가징수·환불 등록도 고를 수 있다
          department={
            calcApplied.length === 1
              ? (list.data?.find((d) => d.id === calcApplied[0]) ?? null)
              : null
          }
          onlyDepartments={calcApplied}
          onClose={() => setCalcApplied(null)}
          onApplied={() => {
            setCalcApplied(null)
            void qc.invalidateQueries()
          }}
        />
      )}

      {confirm === 'some' && (
        <Confirm
          danger
          title="선택한 부서 삭제"
          message={
            <>
              선택한 <b>{selected.length}개</b> 부서를 지웁니다. 그 부서의 수강 자료도 함께
              사라집니다. 계속할까요?
            </>
          }
          busy={remove.isPending}
          onConfirm={() => remove.mutate(selected)}
          onClose={() => setConfirm(null)}
        />
      )}

      {confirm === 'all' && (
        <Confirm
          danger
          title="부서정보 전체 삭제"
          confirmText="모두 삭제"
          message={
            <>
              이 작업은 <b>{app.workspace?.name}</b> 작업공간의 부서{' '}
              <b>{(list.data ?? []).length}개</b>를 모두 삭제합니다.
              <div style={{ marginTop: 8, lineHeight: 1.9 }}>
                함께 사라지는 것:
                <br />· 이 부서들의 수강 자료{' '}
                <b>{(list.data ?? []).reduce((s, d) => s + d.enrollmentCount, 0)}건</b>과 금액
                <br />· 이 작업공간의 부서 차감 우선순위
              </div>
              <div style={{ marginTop: 10 }}>
                삭제 직전에 <b>자동으로 백업</b>됩니다. 다른 작업공간의 자료는 그대로입니다.
              </div>
            </>
          }
          busy={removeAll.isPending}
          onConfirm={() => removeAll.mutate()}
          onClose={() => setConfirm(null)}
        />
      )}
    </div>
  )
}

function DepartmentModal({
  value,
  onClose,
  onSaved,
}: {
  value: Department | null
  onClose: () => void
  /** `feesChanged` — 기존 부서의 기준금액이 바뀌었는가. `calculated` — 자동 계산으로 */
  onSaved: (feesChanged: boolean, calculated: boolean) => void
}) {
  const app = useApp()
  const toast = useToast()
  const customFee = useFeature('customFee')
  const items = app.boot.costItems

  const [form, setForm] = useState<DepartmentInput>({
    name: value?.name ?? '',
    className: value?.className ?? '',
    teacher: value?.teacher ?? '',
    days: value?.days ?? '',
    note: value?.note ?? '',
    fees: items.map<Fee>((it) => ({
      itemCode: it.code,
      amount: value?.fees.find((f) => f.itemCode === it.code)?.amount ?? 0,
    })),
    capacity: value?.capacity ?? null,
    allowedGrades: value?.allowedGrades ?? [],
    customSessions: value?.customSessions ?? 0,
  })

  // ── 수강료 자동 계산 (v0.1.15)
  const saved = useQuery({
    queryKey: ['fee-rule', value?.id],
    queryFn: () => api.feeRuleGet(value!.id),
    enabled: value !== null,
    staleTime: 0,
  })
  const [draft, setDraft] = useState<FeeSetting | null>(
    value ? null : { rules: [], daySessions: [] },
  )
  const [applyCalc, setApplyCalc] = useState(false)
  useEffect(() => {
    if (saved.isFetchedAfterMount && saved.data) setDraft((d) => d ?? saved.data)
  }, [saved.data, saved.isFetchedAfterMount])
  const setting = draft ?? { rules: [], daySessions: [] }

  const calcInput = {
    departmentId: value?.id ?? null,
    days: form.days ?? '',
    customSessions: form.customSessions,
    fees: form.fees,
    setting,
  }
  const calc = useQuery({
    queryKey: ['fee-draft', app.workspaceId, calcInput],
    queryFn: () => api.feeRuleDraft(app.workspaceId!, calcInput),
    enabled: setting.rules.length > 0,
    staleTime: 0,
    placeholderData: (prev) => prev,
  })
  const waiting = setting.rules.length > 0 && applyCalc && (calc.isPlaceholderData || !calc.data)
  const blocked = setting.rules.length > 0 && applyCalc && !!calc.data?.problem

  /** 저장할 기준금액 — 켜 둔 때만 계산 결과로 바꾼다 */
  const fees = form.fees.map((f) => {
    const c = calc.data?.items.find((i) => i.itemCode === f.itemCode)
    const auto = setting.rules.some((r) => r.itemCode === f.itemCode)
    return auto && applyCalc && c?.calculated != null ? { ...f, amount: c.calculated } : f
  })

  const save = useMutation({
    mutationFn: () =>
      api.departmentSave(app.workspaceId!, value?.id ?? null, { ...form, fees }, draft),
    onSuccess: () => {
      toast.ok('저장되었습니다.')
      // 기존 부서의 기준금액이 바뀌었는지 — 바뀌었으면 화면이 [금액 반영]을 이어 연다.
      const feesChanged =
        value !== null &&
        fees.some(
          (f) => (value.fees.find((v) => v.itemCode === f.itemCode)?.amount ?? 0) !== f.amount,
        )
      onSaved(feesChanged, applyCalc && setting.rules.length > 0)
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  function setFee(code: string, amount: number) {
    setForm((f) => ({
      ...f,
      fees: f.fees.map((x) => (x.itemCode === code ? { ...x, amount } : x)),
    }))
  }

  return (
    <Modal
      wide
      title={value ? '부서 수정' : '부서 추가'}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>취소</Button>
          <Button variant="primary" onClick={() => save.mutate()}
            disabled={save.isPending || draft === null || waiting || blocked}
            title={blocked ? '계산할 수 없는 항목이 있습니다. 고치거나 반영을 끄고 저장하세요' : undefined}
          >
            {save.isPending ? '저장 중…' : '저장'}
          </Button>
        </>
      }
    >
      <div className="grid4">
        <Field label="부서명">
          <Input
            autoFocus
            value={form.name}
            placeholder="로봇과학"
            onChange={(e) => setForm({ ...form, name: e.target.value })}
          />
        </Field>
        <Field label="반명">
          <Input
            value={form.className ?? ''}
            placeholder="A반"
            onChange={(e) => setForm({ ...form, className: e.target.value })}
          />
        </Field>
        <Field label="강사명">
          <Input
            value={form.teacher ?? ''}
            onChange={(e) => setForm({ ...form, teacher: e.target.value })}
          />
        </Field>
        <Field label="요일">
          <Input
            value={form.days ?? ''}
            placeholder="월,수"
            onChange={(e) => setForm({ ...form, days: e.target.value })}
          />
        </Field>
      </div>

      <div style={{ height: 16 }} />
      <div className="card__title" style={{ marginBottom: 8 }}>
        운영 조건
      </div>
      <div className="formRow">
        <label className="field__label">정원</label>
        <div className="inlineRow">
          <Input
            type="number"
            min={1}
            style={{ width: 96 }}
            value={form.capacity ?? ''}
            placeholder="미설정"
            onChange={(e) => {
              // 비우면 **미설정**이다. 0 으로 적어 두면 충원율이 거짓으로
              // 100% 가 되므로 빈 칸과 0 을 또렷이 가른다.
              const v = e.target.value.trim()
              setForm({ ...form, capacity: v === '' ? null : Number(v) })
            }}
          />
          <span className="muted">명</span>
          {form.capacity !== null && (
            <button type="button" className="linkBtn" onClick={() => setForm({ ...form, capacity: null })}>
              미설정으로
            </button>
          )}
        </div>
      </div>
      <div className="hint" style={{ marginBottom: 10 }}>
        비워 두면 <b>정원 미설정</b>입니다. 남은 자리와 충원율을 세지 않습니다.
      </div>

      <div className="formRow">
        <label className="field__label">맞춤형 프로그램 차시</label>
        <div className="inlineRow">
          <Input
            type="number"
            min={0}
            style={{ width: 96 }}
            value={form.customSessions}
            onChange={(e) =>
              setForm({ ...form, customSessions: Math.max(0, Number(e.target.value) || 0) })
            }
          />
          <span className="muted">차시 (1회 수업당)</span>
        </div>
      </div>
      <div className="hint" style={{ marginBottom: 10 }}>
        <b>0차시 = 맞춤형 프로그램 아님</b>입니다. 1 이상으로 두면 [맞춤형 강사료] 화면에서 실제
        수업일과 강사료를 셉니다. 날짜마다 차시를 따로 고치거나 휴강·보강을 넣는 일은 그 화면에서
        합니다.
        {customFee.ready &&
          !customFee.on &&
          ' [맞춤형 강사료] 화면은 지금 숨겨 두었습니다 — [시스템 설정 › 일반 설정]에서 다시 켤 수 있습니다.'}
      </div>

      <div className="formRow">
        <label className="field__label">수강 가능 학년</label>
        <div>
          <div className="inlineRow" style={{ flexWrap: 'wrap' }}>
            {GRADES.map((g) => (
              <label key={g} className="checkItem">
                <input
                  type="checkbox"
                  checked={form.allowedGrades.includes(g)}
                  onChange={() =>
                    setForm({ ...form, allowedGrades: toggleGrade(form.allowedGrades, g) })
                  }
                />
                {g}학년
              </label>
            ))}
            <span className="toolbar__spacer" />
            <button
              type="button"
              className="linkBtn"
              onClick={() => setForm({ ...form, allowedGrades: [...GRADES] })}
            >
              전체 선택
            </button>
            <button
              type="button"
              className="linkBtn"
              onClick={() => setForm({ ...form, allowedGrades: [] })}
            >
              전체 해제
            </button>
          </div>
          <div className="hint" style={{ marginTop: 6 }}>
            지금 설정: <b>{gradeText(form.allowedGrades)}</b>
            {form.allowedGrades.length === 0 && (
              <> — 모두 해제하면 <b>미설정</b>입니다. ‘전 학년 불가’가 아닙니다.</>
            )}
          </div>
        </div>
      </div>

      <div style={{ height: 16 }} />
      {saved.isError && <Notice tone="bad">{errorMessage(saved.error)}</Notice>}
      <FeeRuleEditor
        items={items}
        days={form.days ?? ''}
        onDays={(v) => {
          setForm({ ...form, days: v })
          setApplyCalc(true)
        }}
        setting={setting}
        onSetting={(s) => {
          setDraft(s)
          setApplyCalc(s.rules.length > 0)
        }}
        fees={form.fees}
        onFee={setFee}
        calc={setting.rules.length > 0 ? calc.data : undefined}
        applyCalc={applyCalc}
        onApplyCalc={setApplyCalc}
      />

      <div style={{ height: 12 }} />
      <Field label="비고">
        <Input value={form.note ?? ''} onChange={(e) => setForm({ ...form, note: e.target.value })} />
      </Field>
    </Modal>
  )
}
