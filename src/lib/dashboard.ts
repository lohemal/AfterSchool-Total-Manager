/** 대시보드 비교표의 검색·정렬·표시 규칙. 화면 없이 시험할 수 있게 따로 둔다. */

import type { DashDeptRow, DashDeptStatus } from '@/ipc/types'
import { won } from '@/lib/format'

/** 늘면 `+3`, 줄면 `-2`, 그대로면 `0`. 색만으로 뜻을 전하지 않는다. */
export function signed(n: number): string {
  return n > 0 ? `+${won(n)}` : won(n)
}

/** 증감률. 이전 값이 0이면 나눌 수 없으므로 `—`. */
export function percent(previous: number, current: number): string {
  if (previous === 0) return '—'
  const p = ((current - previous) / previous) * 100
  if (p === 0) return '0%'
  return `${p > 0 ? '+' : '-'}${Math.abs(p).toFixed(1)}%`
}

export function deltaTone(n: number): 'up' | 'down' | 'same' {
  return n > 0 ? 'up' : n < 0 ? 'down' : 'same'
}

/** 줄 번호. 두 작업공간의 부서 id는 서로 겹치지 않는다. */
export function rowId(r: DashDeptRow): number {
  return r.currentDepartmentId ?? -(r.previousDepartmentId ?? 0)
}

/** 증감. 짝을 정하지 못한 부서(`CHECK`)는 견주지 않는다. */
export function rowDelta(r: DashDeptRow): number | null {
  return r.status === 'CHECK' ? null : r.currentCount - r.previousCount
}

/** 신규 + 종료. 증감이 0이어도 구성원이 바뀌었으면 0이 아니다. */
export function rowMoved(r: DashDeptRow): number | null {
  return r.newCount === null || r.endedCount === null ? null : r.newCount + r.endedCount
}

/** 변동 있는 부서 — 신규·종료가 있거나, 한쪽에만 있거나, 확인이 필요하다. */
export function isChanged(r: DashDeptRow): boolean {
  return r.status !== 'BOTH' || (rowMoved(r) ?? 0) > 0
}

export function statusLabel(status: DashDeptStatus): string {
  switch (status) {
    case 'BOTH':
      return '계속 운영'
    case 'CURRENT_ONLY':
      return '현재만 운영'
    case 'PREVIOUS_ONLY':
      return '이전만 운영'
    case 'CHECK':
      return '확인 필요'
  }
}

export type DashSort = 'DEFAULT' | 'DELTA' | 'MOVED'

export const DASH_SORTS: { value: DashSort; label: string }[] = [
  { value: 'DEFAULT', label: '기본 부서 순서' },
  { value: 'DELTA', label: '증감순 (증가 → 감소)' },
  { value: 'MOVED', label: '변동 큰 순 (신규+종료 인원)' },
]

/**
 * 검색·필터·정렬. 받은 차례가 기본 부서 순서이고 같은 값끼리는 그 차례를 지킨다.
 * 견줄 수 없는 부서는 증감순·변동순에서 맨 뒤에 둔다.
 */
export function viewRows(
  rows: DashDeptRow[],
  opt: { search: string; changedOnly: boolean; sort: DashSort },
): DashDeptRow[] {
  const q = opt.search.trim().toLowerCase()
  const out = rows.filter(
    (r) => (!q || r.label.toLowerCase().includes(q)) && (!opt.changedOnly || isChanged(r)),
  )
  if (opt.sort === 'DEFAULT') return out
  const pick = opt.sort === 'DELTA' ? rowDelta : rowMoved
  return out.sort((a, b) => {
    const x = pick(a)
    const y = pick(b)
    if (x === null || y === null) return Number(x === null) - Number(y === null)
    return y - x
  })
}

export interface DashSum {
  previous: number
  current: number
  joined: number
  ended: number
}

/** 넘긴 줄만의 합계. 신규·종료에는 `CHECK` 부서가 들어가지 않는다. */
export function sumRows(rows: DashDeptRow[]): DashSum {
  const sum: DashSum = { previous: 0, current: 0, joined: 0, ended: 0 }
  for (const r of rows) {
    sum.previous += r.previousCount
    sum.current += r.currentCount
    sum.joined += r.newCount ?? 0
    sum.ended += r.endedCount ?? 0
  }
  return sum
}
