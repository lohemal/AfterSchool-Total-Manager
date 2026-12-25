import { describe, expect, it } from 'vitest'

import type { DashDeptRow, DashDeptStatus } from '@/ipc/types'
import { isChanged, percent, rowDelta, rowId, signed, sumRows, viewRows } from './dashboard'

let next = 1
function row(
  label: string,
  previousCount: number,
  currentCount: number,
  newCount: number | null,
  endedCount: number | null,
  status: DashDeptStatus = 'BOTH',
): DashDeptRow {
  const id = next++
  return {
    previousDepartmentId: status === 'CURRENT_ONLY' ? null : id,
    currentDepartmentId: status === 'PREVIOUS_ONLY' ? null : id + 1000,
    label,
    status,
    previousCount,
    currentCount,
    newCount,
    endedCount,
    keptCount: newCount === null ? null : currentCount - newCount,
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
  it('인원이 같아도 구성원이 바뀌면 변동이다', () => {
    expect(rowDelta(art)).toBe(0)
    expect(isChanged(art)).toBe(true)
    expect(isChanged(still)).toBe(false)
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
    expect(sumRows(all)).toEqual({ previous: 65, current: 59, joined: 6, ended: 7 })
    expect(sumRows([robot])).toEqual({ previous: 18, current: 20, joined: 3, ended: 1 })
  })

  it('줄 번호는 겹치지 않는다', () => {
    expect(new Set(all.map(rowId)).size).toBe(all.length)
  })
})
