/** 대시보드 비교 Excel 내려받기 — 학생 명단을 넣을지, 어느 부서를 낼지 고른다. */

import { useMutation } from '@tanstack/react-query'
import { useState } from 'react'

import { Modal } from '@/components/Modal'
import { useToast } from '@/components/Toast'
import { Button, Notice } from '@/components/ui'
import { api } from '@/ipc/api'
import type { DashFilter } from '@/ipc/types'
import { saveExport } from '@/lib/saveFile'

export function DashExportModal({
  workspaceId,
  compareIds,
  total,
  filter,
  onClose,
}: {
  workspaceId: number
  compareIds: number[]
  /** 전체 부서 수 */
  total: number
  /** 화면에서 검색·필터를 쓰고 있을 때만 준다 */
  filter: DashFilter | null
  onClose: () => void
}) {
  const toast = useToast()
  const [students, setStudents] = useState(false)
  const [filtered, setFiltered] = useState(false)
  const canFilter = filter !== null && filter.keys.length > 0

  const run = useMutation({
    mutationFn: () =>
      saveExport(
        () =>
          api.dashboardExport(workspaceId, compareIds, students, filtered && canFilter ? filter : null),
        toast,
        (r) => `부서 ${r.rows}개`,
      ),
    onSuccess: (saved) => {
      if (saved) onClose()
    },
  })

  return (
    <Modal
      title="수강 현황 Excel 내려받기"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose} disabled={run.isPending}>
            취소
          </Button>
          <Button variant="primary" onClick={() => run.mutate()} disabled={run.isPending}>
            {run.isPending ? '만드는 중…' : 'Excel 내려받기'}
          </Button>
        </>
      }
    >
      <fieldset className="choices">
        <legend>내용</legend>
        <label>
          <input type="radio" checked={!students} onChange={() => setStudents(false)} />
          <span>
            통계만
            <span className="hint">전체 현황 · 부서별 현황. 학생 이름이 들어가지 않습니다.</span>
          </span>
        </label>
        <label>
          <input type="radio" checked={students} onChange={() => setStudents(true)} />
          <span>
            학생 상세 포함
            <span className="hint">
              {compareIds.length > 0 ? '변동 명단과 기간별 수강 이력을' : '수강생 명단을'} 더합니다.
              연락처는 넣지 않습니다.
            </span>
          </span>
        </label>
      </fieldset>
      <fieldset className="choices">
        <legend>부서 범위</legend>
        <label>
          <input type="radio" checked={!filtered} onChange={() => setFiltered(false)} />
          <span>전체 부서 ({total}개)</span>
        </label>
        <label>
          <input
            type="radio"
            checked={filtered}
            disabled={!canFilter}
            onChange={() => setFiltered(true)}
          />
          <span>
            현재 검색·필터 결과{canFilter && ` (${filter.keys.length}개)`}
            <span className="hint">
              {filter === null
                ? '검색어나 ‘변동 있는 부서만 보기’를 쓰고 있을 때 고를 수 있습니다.'
                : canFilter
                  ? `${filter.condition} — 이 조건을 파일에 함께 적습니다.`
                  : '조건에 맞는 부서가 없습니다.'}
            </span>
          </span>
        </label>
      </fieldset>
      {students && (
        <Notice tone="warn">학생 이름이 들어 있는 파일입니다. 보관과 전달에 주의해 주세요.</Notice>
      )}
    </Modal>
  )
}
