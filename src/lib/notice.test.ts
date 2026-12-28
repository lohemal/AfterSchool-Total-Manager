import { describe, expect, it } from 'vitest'

import type { NoticeDetail, NoticeRow } from '@/ipc/types'

import {
  buildText,
  classText,
  DEFAULT_PHONES,
  DEFAULT_TEMPLATE,
  filterNotices,
  groupNotices,
  render,
  SAMPLE,
  setPhone,
  unknownTokens,
  type NoticeGroup,
  type PhoneOpts,
} from './notice'

const d = (o: Partial<NoticeDetail>): NoticeDetail => ({ ...SAMPLE, ...o })
const one = (o: Partial<NoticeDetail>): NoticeGroup => groupNotices([d(o)])[0]
const text = (g: NoticeGroup, opts: PhoneOpts = DEFAULT_PHONES) =>
  buildText(g, DEFAULT_TEMPLATE, opts)

describe('개별 문구', () => {
  it('추가에는 주 연락처가, 취소에는 연락처가 없이 나온다', () => {
    expect(text(one({}))).toBe(
      '선생님~ 3학년 2반 12번 김가명 학생 A반 추가 신청했습니다.\n연락처: 010-0000-0001',
    )
    expect(text(one({ kind: 'CANCEL' }))).toBe('선생님~ 3학년 2반 김가명 학생 취소했습니다.')
  })

  it('연락처가 없으면 줄 전체를 뺀다', () => {
    expect(text(one({ phone: ' ' }))).toBe(
      '선생님~ 3학년 2반 12번 김가명 학생 A반 추가 신청했습니다.',
    )
  })

  it('수강반 이름이 무엇이든 반이 겹치거나 홀로 남지 않는다', () => {
    const line = (deptClassName: string) => text(one({ deptClassName, phone: '' }))
    expect(line('A')).toContain('학생 A반 추가')
    expect(line('기초')).toContain('학생 기초반 추가')
    expect(line('')).toBe('선생님~ 3학년 2반 12번 김가명 학생 추가 신청했습니다.')
    expect(classText('A반(초급)')).toBe('A반(초급)')
    expect(classText('반도체')).toBe('반도체반')
    expect(text(one({ classNo: '가람', kind: 'CANCEL' }))).toContain('3학년 가람반 김가명')
  })
})

describe('기본 문구의 항목', () => {
  it('지원하지 않는 항목은 그대로 두고 알려 준다', () => {
    expect(render('[학생명] [수강시작일] [부서명] [처리일]', SAMPLE)).toBe(
      '김가명 [수강시작일] 로봇과학 9월 3일',
    )
    expect(unknownTokens('[학생명] [수강시작일] [주 연락처]')).toEqual(['수강시작일'])
  })

  it('문구에 연락처가 있으면 줄을 더하지 않고, 미등록이면 이름표까지 뺀다', () => {
    const t = { ...DEFAULT_TEMPLATE, ADD: '[학생명] 추가\n연락처: [주 연락처]' }
    expect(buildText(one({}), t, DEFAULT_PHONES)).toBe('김가명 추가\n연락처: 010-0000-0001')
    expect(buildText(one({ phone: '' }), t, DEFAULT_PHONES)).toBe('김가명 추가')

    const both = '[학생명] 추가 (연락처: [주연락처] / [보조연락처])'
    expect(render(both, d({ phone2: '' }))).toBe('김가명 추가 (연락처: 010-0000-0001)')
    expect(render(both, d({ phone: '' }))).toBe('김가명 추가 (연락처: 010-0000-0002)')
    expect(render(both, d({ phone: '', phone2: '' }))).toBe('김가명 추가')
  })
})

describe('묶기', () => {
  const list = [
    d({ id: 1, departmentId: 1, deptClassName: 'A반', kind: 'CANCEL', name: '김가명' }),
    d({ id: 2, departmentId: 2, deptClassName: 'B반', name: '이가명', phone: '010-0000-0003' }),
  ]

  it('부서명과 강사가 모두 같은 반만 한 묶음이다', () => {
    expect(groupNotices(list)).toHaveLength(1)
    expect(groupNotices(list)[0].title).toBe('로봇과학 A반·B반')
    const split = (o: Partial<NoticeDetail>) => groupNotices([list[0], { ...list[1], ...o }])
    expect(split({ teacher: '최가명' })).toHaveLength(2)
    expect(split({ deptName: '코딩' })).toHaveLength(2)
    expect(split({ workspaceId: 9 })).toHaveLength(2)
    expect(groupNotices(list.map((x) => ({ ...x, teacher: '' })))).toHaveLength(2)
    // 나뉜 문자에 다른 강사 학생의 연락처가 섞이지 않는다
    const [a, b] = split({ teacher: '최가명' }).map((g) => text(g))
    expect(a).not.toContain('이가명')
    expect(a).not.toContain('010-0000-0003')
    expect(b).toContain('010-0000-0003')
  })

  it('확정한 일괄 문구 모양으로 나온다', () => {
    expect(text(groupNotices(list)[0])).toBe(
      [
        '선생님~ 로봇과학 수강생 변동사항 안내드립니다.',
        '',
        '[취소]',
        '- A반: 3학년 2반 김가명 학생',
        '',
        '[추가]',
        '- B반: 3학년 2반 12번 이가명 학생',
        '  연락처: 010-0000-0003',
        '',
        '확인 부탁드립니다.',
      ].join('\n'),
    )
  })
})

describe('고친 본문과 연락처', () => {
  it('개별 — 고친 글은 두고 연락처 줄만 더하고 뺀다', () => {
    const g = one({})
    const edited = '고친 글\n연락처: 010-0000-0001\n감사합니다.'
    const off = setPhone(edited, g, 'ADD', 'main', false).text
    expect(off).toBe('고친 글\n감사합니다.')
    const second = setPhone(off, g, 'ADD', 'second', true).text
    expect(setPhone(second, g, 'ADD', 'main', true).text).toBe(
      '고친 글\n감사합니다.\n연락처: 010-0000-0001\n보조 연락처: 010-0000-0002',
    )
  })

  it('묶음 — 학생마다 자기 줄 아래에 붙고, 번호가 같은 다른 학생 것은 남는다', () => {
    const g = groupNotices([
      d({ id: 1, kind: 'CANCEL', name: '김가명' }),
      d({ id: 2, name: '이가명', studentNo: 3 }),
      d({ id: 3, name: '이가명이', studentNo: 3 }),
    ])[0]
    const all: PhoneOpts = {
      ADD: { main: true, second: false },
      CANCEL: { main: true, second: false },
    }
    const full = text(g, all)
    expect(full.match(/연락처:/g)).toHaveLength(3)

    const off = setPhone(full, g, 'ADD', 'main', false).text
    expect(off).toContain('김가명 학생\n  연락처: 010-0000-0001')
    expect(off.match(/연락처:/g)).toHaveLength(1)

    // 덧붙인 말이 있어도 그 학생 줄을 찾고, 지운 학생은 알려 준다
    const edited = off
      .replace('3번 이가명 학생', '3번 이가명 학생(신규)')
      .replace('- A반: 3학년 2반 3번 이가명이 학생\n', '')
    const on = setPhone(edited, g, 'ADD', 'main', true)
    expect(on.text).toContain('이가명 학생(신규)\n  연락처: 010-0000-0001')
    expect(on.missed).toEqual(['이가명이'])
    expect(setPhone(on.text, g, 'ADD', 'main', false).text).toBe(edited)
  })
})

it('취소 묶음에 동명이인이 있으면 번호로 가르고 연락처도 제 줄에 붙는다', () => {
  const g = groupNotices([
    d({ id: 1, kind: 'CANCEL', studentNo: 12, phone: '010-0000-0012' }),
    d({ id: 2, kind: 'CANCEL', studentNo: 13, phone: '010-0000-0013' }),
  ])[0]
  const r = setPhone(text(g), g, 'CANCEL', 'main', true)
  expect(r.missed).toEqual([])
  expect(r.text).toContain('2반 김가명(12번) 학생\n  연락처: 010-0000-0012\n')
  expect(r.text).toContain('2반 김가명(13번) 학생\n  연락처: 010-0000-0013\n')
  expect(setPhone(r.text, g, 'CANCEL', 'main', false).text).toBe(text(g))

  // 12번이 취소했다가 다시 들어와도 추가용 번호는 추가 줄에 붙는다
  const mixed = groupNotices([
    d({ id: 1, kind: 'CANCEL', studentNo: 12, phone: '010-0000-0012' }),
    d({ id: 2, kind: 'CANCEL', studentNo: 13, phone: '010-0000-0013' }),
    d({ id: 3, kind: 'ADD', studentNo: 12, phone: '010-0000-0012' }),
  ])[0]
  const [cancel, add] = text(mixed).split('[추가]')
  expect(cancel).not.toContain('010-')
  expect(add).toContain('2반 12번 김가명 학생\n  연락처: 010-0000-0012')
})

it('목록을 상태·기간·이름으로 거른다', () => {
  const row = (o: Partial<NoticeRow>): NoticeRow => ({ ...SAMPLE, deptLabel: '로봇과학A반', ...o })
  const rows = [
    row({ id: 1, at: '2026-09-01 23:59:00' }),
    row({ id: 2, at: '2026-09-02 00:00:00', status: 'HELD' }),
    row({ id: 3, at: '2026-09-03 10:00:00', name: '박가명', kind: 'CANCEL' }),
  ]
  const none = {
    status: '',
    kind: '',
    from: '',
    to: '',
    departmentId: '',
    grade: '',
    query: '',
  } as const
  const ids = (o: object) => filterNotices(rows, { ...none, ...o }).map((r) => r.id)
  expect(ids({})).toEqual([1, 2, 3])
  expect(ids({ status: 'PENDING' })).toEqual([1, 3])
  expect(ids({ from: '2026-09-02', to: '2026-09-02' })).toEqual([2])
  expect(ids({ kind: 'CANCEL', query: '박' })).toEqual([3])
})
