/**
 * 정산 데이터 일괄 생성 (v0.1.13) — [정산 데이터 생성] · [지원금 사용 대장]이 함께 쓴다.
 *
 * 새 엔진이 아니다. 서버가 고른 작업공간마다 기존 정산 생성을 **기간 순으로 하나씩**
 * 부른다(앞 작업공간의 지원금 사용액이 뒤 작업공간 계산에 쓰이기 때문). 실패하면 그
 * 자리에서 멈추고 앞의 성공은 남긴다. 다시 열면 상태를 새로 읽으므로 최신이 된 곳은
 * 저절로 빠진다.
 */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'

import { api, errorMessage } from '@/ipc/api'
import type { BulkResult, BulkTarget } from '@/ipc/types'

import { Confirm, Modal } from './Modal'
import { useToast } from './Toast'
import { Button, Empty, Notice } from './ui'

export function stateText(state: string): string {
  if (state === 'FRESH') return '최신'
  if (state === 'NONE') return '정산 없음'
  return '재정산 필요'
}

const OUTCOME: Record<string, string> = {
  DONE: '✓ 생성',
  CASCADE: '✓ 함께 재생성',
  FAILED: '✕ 실패',
  NOT_RUN: '처리하지 않음',
}

export function BulkSettleModal({
  yearId,
  workspaceIds,
  scopeLabel,
  onClose,
  onDone,
}: {
  yearId: number
  /** 지원금 사용 대장의 기간처럼 범위를 좁힐 때. 없으면 학년도 전체 */
  workspaceIds?: number[]
  scopeLabel: string
  onClose: () => void
  onDone?: () => void
}) {
  const qc = useQueryClient()
  const toast = useToast()
  const list = useQuery({
    queryKey: ['bulk-targets', yearId, workspaceIds?.join(',') ?? 'all'],
    queryFn: () => api.settlementBulkTargets(yearId, workspaceIds ?? null),
  })
  const rows: BulkTarget[] = list.data ?? []
  const [picked, setPicked] = useState<Set<number>>(new Set())
  const [asking, setAsking] = useState(false)
  const [results, setResults] = useState<BulkResult[] | null>(null)

  // 기본 선택 — 정산 없음 · 재정산 필요만. 최신은 고르지 않는다.
  useEffect(() => {
    if (list.data) setPicked(new Set(list.data.filter((r) => r.state !== 'FRESH').map((r) => r.workspaceId)))
  }, [list.data])

  const chosen = rows.filter((r) => picked.has(r.workspaceId))
  const creates = chosen.filter((r) => r.state === 'NONE').length
  const regens = chosen.length - creates
  const skips = rows.length - chosen.length

  const run = useMutation({
    mutationFn: () => api.settlementBulkRun(yearId, chosen.map((r) => r.workspaceId)),
    onSuccess: (r) => {
      setResults(r)
      setAsking(false)
      const failed = r.filter((x) => x.outcome === 'FAILED').length
      if (failed) toast.bad('정산 중 실패한 작업공간이 있어 멈췄습니다.')
      else toast.ok(`정산 데이터 ${r.length}개를 만들었습니다.`)
      void qc.invalidateQueries()
      onDone?.()
    },
    onError: (e) => {
      setAsking(false)
      toast.bad(errorMessage(e))
    },
  })

  const toggle = (id: number) =>
    setPicked((s) => {
      const n = new Set(s)
      if (n.has(id)) n.delete(id)
      else n.add(id)
      return n
    })
  const resultOf = (id: number) => results?.find((r) => r.workspaceId === id)
  const ok = results?.filter((r) => r.outcome === 'DONE' || r.outcome === 'CASCADE').length ?? 0
  const failed = results?.filter((r) => r.outcome === 'FAILED').length ?? 0

  return (
    <Modal
      wide
      title={`일괄 정산 생성 — ${scopeLabel}`}
      onClose={onClose}
      footer={
        <>
          <span className="hint" style={{ marginRight: 'auto' }}>
            {results
              ? `성공 ${ok}개 · 실패 ${failed}개 · 건너뜀 ${rows.filter((r) => !resultOf(r.workspaceId)).length}개`
              : `새로 생성 ${creates}개 · 재생성 ${regens}개 · 건너뜀 ${skips}개`}
          </span>
          <Button onClick={onClose}>닫기</Button>
          {!results && (
            <Button
              variant="primary"
              disabled={chosen.length === 0 || run.isPending}
              onClick={() => setAsking(true)}
            >
              {run.isPending ? '정산 중…' : '정산 생성'}
            </Button>
          )}
          {results && (
            <Button
              onClick={() => {
                setResults(null)
                void list.refetch()
              }}
            >
              상태 다시 읽기
            </Button>
          )}
        </>
      }
    >
      {list.isError && <Notice tone="bad">{errorMessage(list.error)}</Notice>}
      {list.isSuccess && rows.length === 0 && <Empty title="작업공간이 없습니다" />}
      {rows.length > 0 && (
        <div className="tableWrap">
          <table className="table">
            <thead>
              <tr>
                <th style={{ width: 44 }} />
                <th className="left">작업공간</th>
                <th>기간</th>
                <th>상태</th>
                <th className="left">처리</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => {
                const res = resultOf(r.workspaceId)
                return (
                  <tr key={r.workspaceId}>
                    <td>
                      <input
                        type="checkbox"
                        aria-label={`${r.name} 정산`}
                        checked={picked.has(r.workspaceId)}
                        disabled={!!results || run.isPending}
                        onChange={() => toggle(r.workspaceId)}
                      />
                    </td>
                    <td className="left">{r.name}</td>
                    <td>
                      {r.startDate} ~ {r.endDate}
                    </td>
                    <td>
                      <span className={`tag ${r.state === 'FRESH' ? 'tag--free' : r.state === 'NONE' ? 'tag--plain' : 'tag--warn'}`}>
                        {stateText(r.state)}
                      </span>
                    </td>
                    <td className="left">
                      {res ? (
                        <span style={{ color: res.outcome === 'FAILED' ? 'var(--red-600)' : undefined }}>
                          {OUTCOME[res.outcome] ?? res.outcome}
                          {res.message && ` — ${res.message}`}
                        </span>
                      ) : picked.has(r.workspaceId) ? (
                        r.state === 'NONE' ? '생성' : '재생성'
                      ) : (
                        <span className="muted">건너뜀</span>
                      )}
                    </td>
                  </tr>
                )
              })}
            </tbody>
          </table>
        </div>
      )}
      {results && results.some((r) => !rows.some((x) => x.workspaceId === r.workspaceId)) && (
        <Notice tone="info">
          범위 밖에서 앞 정산이 바뀌어 함께 다시 만든 작업공간:{' '}
          {results
            .filter((r) => !rows.some((x) => x.workspaceId === r.workspaceId))
            .map((r) => r.name)
            .join(', ')}
        </Notice>
      )}
      <div className="hint" style={{ marginTop: 10, lineHeight: 1.8 }}>
        고른 작업공간을 <b>기간 순서대로 하나씩</b> 정산합니다(앞 작업공간의 지원금 사용액이 뒤 계산에
        쓰이기 때문). 실패하면 그 자리에서 멈추고 앞에서 만든 정산은 그대로 둡니다. 앞 정산이 바뀌어
        최신이 아니게 된 뒤 작업공간은 함께 다시 만듭니다.
      </div>

      {asking && (
        <Confirm
          title="일괄 정산 생성"
          confirmText="생성"
          message={<>선택한 {chosen.length}개 작업공간의 정산 데이터를 기간 순서대로 생성합니다.</>}
          busy={run.isPending}
          onConfirm={() => run.mutate()}
          onClose={() => setAsking(false)}
        />
      )}
    </Modal>
  )
}
