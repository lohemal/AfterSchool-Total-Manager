/**
 * 이전 작업공간의 수강료 **계산 방법** 가져오기 (v0.1.15).
 *
 * 단가 · 단위 · 요일별 차시만 온다. 금액은 가져오지도 바꾸지도 않는다 — 가져온 뒤
 * [수강료 일괄 계산]에서 지금 기간으로 다시 셈해 확정한다. 부서명과 반명이 정확히 하나
 * 맞을 때만 잇는다.
 */

import { useMutation, useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'

import { api, errorMessage } from '@/ipc/api'
import type { FeeImportStatus } from '@/ipc/types'

import { Modal } from './Modal'
import { useToast } from './Toast'
import { Button, Empty, Field, Notice, Select } from './ui'

const TEXT: Record<FeeImportStatus, string> = {
  READY: '가져올 수 있음',
  HAS_SETTING: '이미 설정 있음 · 고르면 바꿉니다',
  SOURCE_MANUAL: '이전에도 수기 입력',
  NO_MATCH: '이전에 같은 부서가 없음',
  AMBIGUOUS: '어느 부서인지 불명확 · 직접 설정해 주세요',
}

export function FeeRuleImportModal({
  workspaceId,
  onClose,
  onDone,
}: {
  workspaceId: number
  onClose: () => void
  onDone: () => void
}) {
  const toast = useToast()
  const [source, setSource] = useState<number | null>(null)
  const [picked, setPicked] = useState<number[]>([])

  const p = useQuery({
    queryKey: ['fee-rule-import', workspaceId, source],
    queryFn: () => api.feeRuleImportPreview(workspaceId, source),
    staleTime: 0,
  })
  // 이미 설정이 있는 부서는 고르지 않은 채로 둔다 — 의도치 않게 덮어쓰지 않게
  useEffect(() => {
    if (p.data) setPicked(p.data.rows.filter((r) => r.status === 'READY').map((r) => r.departmentId))
  }, [p.data])

  const run = useMutation({
    mutationFn: () => api.feeRuleImport(workspaceId, p.data!.sourceId!, picked),
    onSuccess: (n) => {
      toast.ok(`${n}개 부서의 계산 설정을 가져왔습니다. 금액은 아직 그대로입니다.`)
      onDone()
    },
    onError: (e) => toast.bad(errorMessage(e)),
  })

  const can = (s: FeeImportStatus) => s === 'READY' || s === 'HAS_SETTING'

  return (
    <Modal
      wide
      title="이전 작업공간 설정 가져오기"
      onClose={onClose}
      footer={
        <>
          <span className="hint" style={{ marginRight: 'auto' }}>
            계산 방식 · 단위 · 단가 · 요일별 차시만 가져옵니다. 금액은 바뀌지 않습니다.
          </span>
          <Button onClick={onClose}>취소</Button>
          <Button
            variant="primary"
            disabled={picked.length === 0 || run.isPending || p.isFetching}
            onClick={() => run.mutate()}
          >
            {picked.length}개 부서 가져오기
          </Button>
        </>
      }
    >
      {p.isError && <Notice tone="bad">{errorMessage(p.error)}</Notice>}
      {p.data && p.data.sourceId === null && (
        <Empty title="이전 작업공간이 없습니다">
          같은 학년도에서 지금보다 앞선 기간의 작업공간이 있어야 가져올 수 있습니다.
        </Empty>
      )}
      {p.data && p.data.sourceId !== null && (
        <>
          <Field label="가져올 작업공간">
            <Select value={p.data.sourceId} onChange={(e) => setSource(Number(e.target.value))}>
              {p.data.candidates.map(([id, name]) => (
                <option key={id} value={id}>
                  {name}
                </option>
              ))}
            </Select>
          </Field>
          <div className="tableWrap" style={{ marginTop: 10, maxHeight: 360 }}>
            <table className="table">
              <thead>
                <tr>
                  <th className="check" />
                  <th className="left">부서</th>
                  <th className="left">가져올 설정</th>
                  <th className="left">상태</th>
                </tr>
              </thead>
              <tbody>
                {p.data.rows.map((r) => (
                  <tr key={r.departmentId}>
                    <td className="check">
                      <input
                        type="checkbox"
                        aria-label={`${r.deptLabel} 가져오기`}
                        disabled={!can(r.status)}
                        checked={picked.includes(r.departmentId)}
                        onChange={() =>
                          setPicked((v) =>
                            v.includes(r.departmentId)
                              ? v.filter((x) => x !== r.departmentId)
                              : [...v, r.departmentId],
                          )
                        }
                      />
                    </td>
                    <td className="left">{r.deptLabel}</td>
                    <td className="left">{r.sourceText || <span className="muted">—</span>}</td>
                    <td className="left">
                      <span className={can(r.status) ? undefined : 'muted'}>{TEXT[r.status]}</span>
                    </td>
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
