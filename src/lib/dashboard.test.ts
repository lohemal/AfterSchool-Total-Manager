import { describe, expect, it } from 'vitest'

import type { DashDeptRow, DashDeptStatus } from '@/ipc/types'
import {
  conditionText,
  effectivePicks,
  parsePicks,
  percent,
  rowMoved,
  shortLabels,
  signed,
  sumRows,
  trendPath,
  trendPoints,
  viewRows,
} from './dashboard'

let next = 1
function row(
  label: string,
  previousCount: number,
  currentCount: number,
  newCount: number | null,
  endedCount: number | null,
  status: DashDeptStatus = 'BOTH',
): DashDeptRow {
  const check = status === 'CHECK'
  return {
    key: next++,
    label,
    status,
    counts: [
      status === 'CURRENT_ONLY' ? null : previousCount,
      status === 'PREVIOUS_ONLY' ? null : currentCount,
    ],
    delta: check ? null : currentCount - previousCount,
    newCount,
    endedCount,
    keptCount: newCount === null ? null : currentCount - newCount,
    changed: status !== 'BOTH' || newCount !== 0 || endedCount !== 0,
  }
}

const robot = row('로봇과학A', 18, 20, 3, 1)
const art = row('미술A', 20, 20, 2, 2)
const still = row('바둑', 7, 7, 0, 0)
const violin = row('바이올린A', 15, 12, 1, 4)
const empty = row('코딩', 0, 0, 0, 0, 'CURRENT_ONLY')
const check = row('한자', 5, 0, null, null, 'CHECK')
const all = [robot, art, still, violin, empty, check]
const names = (rows: DashDeptRow[]) => rows.map((r) => r.label)

describe('증감 표시', () => {
  it('부호를 늘 붙이고 0은 그대로 둔다', () => {
    expect([signed(5), signed(-3), signed(0), signed(1200)]).toEqual(['+5', '-3', '0', '+1,200'])
  })

  it('이전이 0이면 증감률을 내지 않는다', () => {
    expect(percent(0, 5)).toBe('—')
    expect(percent(0, 0)).toBe('—')
    expect(percent(250, 255)).toBe('+2.0%')
    expect(percent(20, 15)).toBe('-25.0%')
    expect(percent(20, 20)).toBe('0%')
  })
})

describe('부서 표', () => {
  it('인원이 같아도 구성원이 바뀌면 변동 인원이 있다', () => {
    expect([art.delta, rowMoved(art), rowMoved(check)]).toEqual([0, 4, null])
  })

  it('변동만 보기는 새로 생긴 부서와 확인 필요도 남긴다', () => {
    expect(names(viewRows(all, { search: '', changedOnly: true, sort: 'DEFAULT' }))).toEqual([
      '로봇과학A',
      '미술A',
      '바이올린A',
      '코딩',
      '한자',
    ])
  })

  it('부서명으로 찾는다', () => {
    expect(names(viewRows(all, { search: ' 로봇 ', changedOnly: false, sort: 'DEFAULT' }))).toEqual([
      '로봇과학A',
    ])
  })

  it('증감순과 변동 큰 순은 기준이 다르고 확인 필요는 맨 뒤다', () => {
    const by = (sort: 'DELTA' | 'MOVED') =>
      names(viewRows(all, { search: '', changedOnly: false, sort }))
    expect(by('DELTA')).toEqual(['로봇과학A', '미술A', '바둑', '코딩', '바이올린A', '한자'])
    expect(by('MOVED')).toEqual(['바이올린A', '로봇과학A', '미술A', '바둑', '코딩', '한자'])
    expect(all[0]).toBe(robot) // 받은 배열은 그대로
  })

  it('합계는 넘긴 줄만 더한다', () => {
    expect(sumRows(all, 2)).toEqual({ counts: [65, 59], joined: 6, ended: 7 })
    expect(sumRows([robot], 2)).toEqual({ counts: [18, 20], joined: 3, ended: 1 })
  })

  it('Excel 에 적을 조건을 글로 만든다', () => {
    expect(conditionText(' 로봇 ', true)).toBe('부서명 검색 ‘로봇’ · 변동 있는 부서만')
    expect(conditionText(' ', false)).toBe('')
  })
})

describe('작업공간 이름 줄이기', () => {
  it('연도를 떼고, 구분이 안 되면 원래 이름을 쓴다', () => {
    expect(shortLabels(['2026년 9월', '여름방학', '2027년 1월'])).toEqual(['9월', '여름방학', '1월'])
    const same = ['2026년 특강', '2027년 특강', '1기']
    expect(shortLabels(same)).toEqual(same)
    expect(shortLabels(['2026년', '1기', '2기'])).toEqual(['2026년', '1기', '2기'])
    expect(shortLabels(['2026년 9월', '2026년 10월'])).toEqual(['2026년 9월', '2026년 10월'])
  })
})

describe('고른 비교 작업공간', () => {
  it('고른 적이 없으면 직전, 일부러 모두 해제했으면 없음', () => {
    expect(effectivePicks([1, 2, 3], undefined)).toEqual([3])
    expect(effectivePicks([1, 2, 3], [])).toEqual([])
    expect(effectivePicks([], undefined)).toEqual([])
  })

  it('사라진 id 는 빼고 날짜순으로 놓으며, 남는 것이 없으면 직전으로 돌아간다', () => {
    expect(effectivePicks([5, 2, 9], [9, 77, 5])).toEqual([5, 9])
    expect(effectivePicks([5, 2, 9], [77])).toEqual([9])
  })

  it('깨진 저장값은 버린다', () => {
    expect(parsePicks('{')).toEqual({})
    expect(parsePicks('[1]')).toEqual({})
    expect(parsePicks('{"1":[2,3],"4":"x","5":[],"6":["7"]}')).toEqual({ 1: [2, 3], 5: [] })
  })
})

describe('인원 추이', () => {
  it('많을수록 위에 있고 운영하지 않은 때에서 선이 끊긴다', () => {
    const p = trendPoints([18, 20, null, 22], 10, 0, 100)
    expect(p.map((x) => x.y)).toEqual([100, 50, null, 0])
    expect(trendPath(p)).toBe('M5 100.0 L15 50.0 M35 0.0')
  })

  it('늘 0명이거나 변동이 없어도 그릴 수 있다', () => {
    for (const p of [...trendPoints([0, 0], 10, 0, 100), ...trendPoints([7, 7], 10, 0, 100)]) {
      expect(p.y).toBeGreaterThanOrEqual(0)
      expect(p.y).toBeLessThanOrEqual(100)
    }
  })
})
