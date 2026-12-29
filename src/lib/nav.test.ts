import { describe, expect, it } from 'vitest'

import { canShow, defaults, GROUPS, groupOf, parse, reveal, setAll, shownItems, TOP } from './nav'
import { DEFAULT_ON, FEATURES, isOn, type FeatureKey } from './feature'

describe('사이드바 접기·펼치기', () => {
  it('처음에는 수강 관리와 정산 관리만 펼친다', () => {
    expect(defaults()).toEqual({
      base: false,
      enroll: true,
      settle: true,
      ledger: false,
      admin: false,
      system: false,
    })
  })

  it('저장된 상태를 되살리고, 깨졌거나 모르는 값은 기본값으로 둔다', () => {
    expect(parse(JSON.stringify({ system: true, enroll: false }))).toEqual({
      ...defaults(),
      system: true,
      enroll: false,
    })
    expect(parse('{깨짐')).toEqual(defaults())
    expect(parse(null)).toEqual(defaults())
    expect(parse('{"base":"yes","없는그룹":true}')).toEqual(defaults())
  })

  it('이동하면 그 그룹만 펼치고 다른 그룹은 그대로 둔다', () => {
    const s = { ...defaults(), enroll: false }
    expect(reveal(s, '/departments')).toEqual({ ...s, base: true })
    // 자유수강권은 두 그룹에 있다 — 주소로 가른다
    expect(groupOf('/free-voucher')).toBe('settle')
    expect(groupOf('/ledger/free-voucher')).toBe('ledger')
    // 그룹 밖이거나 이미 펼쳐졌으면 같은 값 — 다시 저장하지 않는다
    expect(reveal(s, '/start')).toBe(s)
    expect(reveal(s, '/settlement')).toBe(s)
  })

  it('고른 기능만 메뉴에서 빠지고 나머지 차례는 그대로다', () => {
    const all = { enrollNotice: true, dreamPayment: true, customFee: true }
    const menu = (on: Record<FeatureKey, boolean>) =>
      GROUPS.flatMap((g) => shownItems(g.items, on)).map((i) => i.to)
    const full = GROUPS.flatMap((g) => g.items).map((i) => i.to)
    expect(menu(all)).toEqual(full)
    const paths = { enrollNotice: '/notices', dreamPayment: '/dream-payment', customFee: '/custom-fee' }
    for (const k of Object.keys(FEATURES) as FeatureKey[]) {
      expect(menu({ ...all, [k]: false })).toEqual(full.filter((t) => t !== paths[k]))
    }
    const none = { enrollNotice: false, dreamPayment: false, customFee: false }
    expect(menu(none)).toHaveLength(full.length - 3)
    expect(GROUPS.every((g) => shownItems(g.items, none).length > 0)).toBe(true)
    expect(['/custom-fee', '/dream-payment', '/', '/voucher'].map((t) => canShow(t, none))).toEqual([false, false, true, true])
    expect(canShow('/custom-fee', all)).toBe(true)
  })

  it('저장된 적 없으면 기본값, 저장한 값이 있으면 그 값이다. 설정 이름은 그대로다', () => {
    expect(DEFAULT_ON).toEqual({ enrollNotice: false, dreamPayment: false, customFee: true })
    for (const k of Object.keys(FEATURES) as FeatureKey[]) {
      expect([null, undefined].map((v) => isOn(k, v))).toEqual([DEFAULT_ON[k], DEFAULT_ON[k]])
      expect(isOn(k, '1')).toBe(true)
      expect(isOn(k, '0')).toBe(false)
    }
    // 일부만 저장된 경우 — 저장한 것만 그 값을 따르고 나머지는 기본값이다
    const saved: Partial<Record<FeatureKey, string>> = { dreamPayment: '1' }
    const on = Object.fromEntries(
      (Object.keys(FEATURES) as FeatureKey[]).map((k) => [k, isOn(k, saved[k])]),
    )
    expect(on).toEqual({ enrollNotice: false, dreamPayment: true, customFee: true })
    expect(FEATURES.enrollNotice).toBe('feature.enroll_notice')
    expect(new Set(Object.values(FEATURES)).size).toBe(3)
  })

  it('메뉴가 모두 있고 주소가 겹치지 않는다', () => {
    const all = [...TOP, ...GROUPS.flatMap((g) => g.items)].map((i) => i.to)
    expect(all).toHaveLength(24)
    expect(new Set(all).size).toBe(all.length)
    expect(Object.values(setAll(true)).every(Boolean)).toBe(true)
  })
})
