import { describe, expect, it } from 'vitest'

import { defaults, GROUPS, groupOf, parse, reveal, setAll, TOP } from './nav'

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

  it('기존 메뉴 21개가 모두 있고 주소가 겹치지 않는다', () => {
    const all = [...TOP, ...GROUPS.flatMap((g) => g.items)].map((i) => i.to)
    expect(all).toHaveLength(23)
    expect(new Set(all).size).toBe(all.length)
    expect(Object.values(setAll(true)).every(Boolean)).toBe(true)
  })
})
