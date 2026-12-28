/** 대시보드 비교표의 검색·정렬·표시 규칙. 화면 없이 시험할 수 있게 따로 둔다. */

import type { DashDeptRow, DashDeptStatus, DashPattern } from '@/ipc/types'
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

/** 신규 + 종료. 증감이 0이어도 구성원이 바뀌었으면 0이 아니다. */
export function rowMoved(r: DashDeptRow): number | null {
  return r.newCount === null || r.endedCount === null ? null : r.newCount + r.endedCount
}

/** Excel 의 상태 글자(`DashDeptStatus::label`)와 같게 둔다. */
export function statusLabel(status: DashDeptStatus): string {
  switch (status) {
    case 'BOTH':
      return '계속 운영'
    case 'PAUSED':
      return '중간 미운영'
    case 'CURRENT_ONLY':
      return '신규 개설'
    case 'PREVIOUS_ONLY':
      return '현재 미운영'
    case 'MIDDLE_ONLY':
      return '중간만 운영'
    case 'CHECK':
      return '확인 필요'
  }
}

export const PATTERNS: { value: DashPattern; label: string }[] = [
  { value: 'ALL', label: '전체 기간 계속' },
  { value: 'NEW', label: '신규 수강' },
  { value: 'ENDED', label: '수강 종료' },
  { value: 'RESUMED', label: '중단 후 재수강' },
  { value: 'MIDDLE', label: '중간 기간에만' },
]

/**
 * 좁은 열에 쓰는 이름. `2026년 9월` → `9월`. 줄여서 하나라도 겹치거나 비면
 * 모두 원래 이름을 쓴다. 작업공간이 둘이면 자리가 넉넉하므로 줄이지 않는다.
 */
export function shortLabels(labels: string[]): string[] {
  if (labels.length <= 2) return labels
  const cut = labels.map((s) => s.replace(/^\d{4}(학년도|년)\s*/, '').trim())
  return cut.every((s) => s !== '') && new Set(cut).size === cut.length ? cut : labels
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
    (r) => (!q || r.label.toLowerCase().includes(q)) && (!opt.changedOnly || r.changed),
  )
  if (opt.sort === 'DEFAULT') return out
  const pick = opt.sort === 'DELTA' ? (r: DashDeptRow) => r.delta : rowMoved
  return out.sort((a, b) => {
    const x = pick(a)
    const y = pick(b)
    if (x === null || y === null) return Number(x === null) - Number(y === null)
    return y - x
  })
}

export interface DashSum {
  /** 작업공간 차례대로 */
  counts: number[]
  joined: number
  ended: number
}

/** 넘긴 줄만의 합계. 신규·종료에는 `CHECK` 부서가 들어가지 않는다. */
export function sumRows(rows: DashDeptRow[], periods: number): DashSum {
  const sum: DashSum = { counts: Array<number>(periods).fill(0), joined: 0, ended: 0 }
  for (const r of rows) {
    r.counts.forEach((n, i) => (sum.counts[i] += n ?? 0))
    sum.joined += r.newCount ?? 0
    sum.ended += r.endedCount ?? 0
  }
  return sum
}

/** Excel 에 적어 둘 화면 조건. 거른 것이 없으면 빈 글자. */
export function conditionText(search: string, changedOnly: boolean): string {
  const q = search.trim()
  return [q && `부서명 검색 ‘${q}’`, changedOnly && '변동 있는 부서만'].filter(Boolean).join(' · ')
}

// ─────────────────────────────── 고른 비교 작업공간 기억

/** 작업공간마다 고른 비교 작업공간 id. 빈 목록은 일부러 모두 해제한 것이다. */
export type Picks = Record<string, number[]>

const KEY = 'afterschool.dashboard.compare.v1'

export function parsePicks(raw: string | null): Picks {
  const out: Picks = {}
  try {
    const v: unknown = JSON.parse(raw ?? '')
    if (v && typeof v === 'object' && !Array.isArray(v)) {
      for (const [k, ids] of Object.entries(v)) {
        if (Array.isArray(ids) && ids.every((x) => Number.isInteger(x))) out[k] = ids as number[]
      }
    }
  } catch {
    /* 처음이거나 깨진 값 — 기본값(직전 작업공간) */
  }
  return out
}

export function loadPicks(): Picks {
  try {
    return parsePicks(localStorage.getItem(KEY))
  } catch {
    return {}
  }
}

export function storePicks(p: Picks): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(p))
  } catch {
    /* 저장하지 못해도 이번에는 그대로 쓸 수 있다 */
  }
}

/**
 * 실제로 견줄 id. `before` 는 현재보다 앞선 같은 학년도 작업공간(날짜순)이다.
 * 지워졌거나 다른 학년도인 id 는 여기서 빠지고, 그래서 남는 것이 없으면 직전으로 돌아간다.
 */
export function effectivePicks(before: number[], saved: number[] | undefined): number[] {
  if (saved?.length === 0) return []
  const valid = before.filter((id) => saved?.includes(id))
  return valid.length > 0 ? valid : before.slice(-1)
}

// ─────────────────────────────── 인원 추이 그래프

export interface TrendPoint {
  x: number
  /** 운영하지 않은 때는 null */
  y: number | null
}

/** 점의 자리. 가장 많은 때가 위, 적은 때가 아래다. 1~2명 차이가 과장되지 않게 폭을 4명 이상 잡는다. */
export function trendPoints(
  counts: (number | null)[],
  step: number,
  top: number,
  bottom: number,
): TrendPoint[] {
  const on = counts.filter((n): n is number => n !== null)
  const high = Math.max(...on, 0)
  const low = on.length > 0 ? Math.min(...on) : 0
  const span = Math.max(high - low, 4)
  const base = Math.max(0, (high + low - span) / 2)
  return counts.map((n, i) => ({
    x: step * (i + 0.5),
    y: n === null ? null : bottom - ((n - base) / span) * (bottom - top),
  }))
}

/** 이어진 점끼리의 선. 운영하지 않은 때에서 끊는다. */
export function trendPath(points: TrendPoint[]): string {
  return points
    .map((p, i) =>
      p.y === null ? '' : `${i > 0 && points[i - 1].y !== null ? 'L' : 'M'}${p.x} ${p.y.toFixed(1)}`,
    )
    .filter(Boolean)
    .join(' ')
}
