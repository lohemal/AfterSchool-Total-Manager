/**
 * 사이드바 메뉴와 접기·펼치기 상태 (v0.1.15).
 *
 * 상태는 이 PC 의 화면 설정일 뿐이라 `localStorage` 에 둔다. 업무 DB 에 두지 않으므로
 * 메뉴를 접었다고 자료판이나 정산이 바뀌지 않는다. 읽지 못하면 기본값으로 연다.
 */

import type { FeatureKey } from './feature'

export interface NavItem {
  to: string
  label: string
  /** 사람이 확인해야 할 것이 몇 건인지 알리는 표시 */
  badge?: 'adjustment'
  /** 쓰지 않는 학교가 숨길 수 있는 기능 (`lib/feature`) */
  feature?: FeatureKey
}

export interface NavGroup {
  /** 저장에 쓰는 이름. 화면 글자를 고쳐도 상태가 남도록 따로 둔다 */
  key: string
  label: string
  /** 저장된 상태가 없을 때 펼칠 것인가 */
  open: boolean
  items: NavItem[]
}

/** 그룹에 넣지 않고 늘 보이는 메뉴 */
export const TOP: NavItem[] = [
  { to: '/start', label: '처음 시작하기' },
  { to: '/', label: '대시보드' },
]

export const GROUPS: NavGroup[] = [
  {
    key: 'base',
    label: '기초 데이터',
    open: false,
    items: [
      { to: '/workspaces', label: '작업공간' },
      { to: '/students', label: '학생정보' },
      { to: '/eligibility', label: '지원대상자' },
      { to: '/departments', label: '부서정보' },
    ],
  },
  {
    key: 'enroll',
    label: '수강 관리',
    open: true,
    items: [
      { to: '/roster', label: '수강생 명단' },
      { to: '/capacity', label: '부서별 수강현황' },
      { to: '/student-detail', label: '학생 상세정보' },
      { to: '/notices', label: '수강 변동 안내', feature: 'enrollNotice' },
      { to: '/adjustments', label: '추가징수·환불 관리', badge: 'adjustment' },
      { to: '/changes', label: '변경 이력' },
    ],
  },
  {
    key: 'settle',
    label: '정산 관리',
    open: true,
    items: [
      { to: '/settlement', label: '정산 데이터 생성' },
      { to: '/self-pay', label: '수익자' },
      { to: '/voucher', label: '방과후 이용권' },
      { to: '/free-voucher', label: '자유수강권' },
      { to: '/dream-payment', label: '방과후드림 결제관리', feature: 'dreamPayment' },
    ],
  },
  {
    key: 'ledger',
    label: '지원금 사용 대장',
    open: false,
    items: [
      { to: '/ledger/voucher', label: '방과후 지원금' },
      { to: '/ledger/free-voucher', label: '자유수강권' },
    ],
  },
  {
    key: 'admin',
    label: '행정자료',
    open: false,
    items: [
      { to: '/proposal', label: '품의 양식 받기' },
      { to: '/fee-report', label: '학생별 징수 내역' },
      { to: '/custom-fee', label: '맞춤형 강사료', feature: 'customFee' },
    ],
  },
  {
    key: 'system',
    label: '설정',
    open: false,
    items: [
      { to: '/policy', label: '학년도 지원금 설정' },
      { to: '/system', label: '시스템 설정' },
    ],
  },
]

/** 쓰지 않기로 한 기능을 뺀 메뉴. 차례는 그대로다 */
export function shownItems(items: NavItem[], on: Record<FeatureKey, boolean>): NavItem[] {
  return items.filter((i) => !i.feature || on[i.feature])
}

/** 이 주소가 숨긴 기능의 화면이 아닌가 */
export function canShow(path: string, on: Record<FeatureKey, boolean>): boolean {
  const f = GROUPS.flatMap((g) => g.items).find((i) => i.to === path)?.feature
  return !f || on[f]
}

export type NavState = Record<string, boolean>

const KEY = 'afterschool.nav.v1'

export function defaults(): NavState {
  return Object.fromEntries(GROUPS.map((g) => [g.key, g.open]))
}

/** 저장된 글을 상태로. 없는 그룹·읽을 수 없는 값은 기본값으로 채운다 */
export function parse(raw: string | null): NavState {
  const out = defaults()
  try {
    const v: unknown = JSON.parse(raw ?? '')
    if (v && typeof v === 'object') {
      for (const g of GROUPS) {
        const x = (v as Record<string, unknown>)[g.key]
        if (typeof x === 'boolean') out[g.key] = x
      }
    }
  } catch {
    /* 처음이거나 깨진 값 — 기본값 */
  }
  return out
}

export function load(): NavState {
  try {
    return parse(localStorage.getItem(KEY))
  } catch {
    return defaults()
  }
}

export function store(s: NavState): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(s))
  } catch {
    /* 저장하지 못해도 메뉴는 그대로 쓸 수 있다 */
  }
}

/** 이 주소가 속한 그룹. 그룹 밖(처음 시작하기 · 대시보드)이면 null */
export function groupOf(path: string): string | null {
  return GROUPS.find((g) => g.items.some((i) => i.to === path))?.key ?? null
}

/** 이동한 화면의 그룹만 펼친다. 다른 그룹은 건드리지 않고, 이미 펼쳐졌으면 그대로 돌려준다 */
export function reveal(s: NavState, path: string): NavState {
  const g = groupOf(path)
  return g === null || s[g] ? s : { ...s, [g]: true }
}

export function setAll(open: boolean): NavState {
  return Object.fromEntries(GROUPS.map((g) => [g.key, open]))
}
