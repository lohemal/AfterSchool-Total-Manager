/**
 * 수강 변동 안내 문자 (v0.1.16).
 *
 * 만든 문자는 어디에도 저장하지 않는다. 화면과 떨어뜨려 두어 DOM 없이 시험한다.
 */

import type { NoticeDetail, NoticeKind, NoticeRow, NoticeStatus } from '@/ipc/types'

export const NOTICE_STATUS: Record<NoticeStatus, string> = {
  PENDING: '미안내',
  DONE: '안내 완료',
  SKIP: '안내 불필요',
  HELD: '숨긴 동안 생김',
}

export const NOTICE_KIND: Record<NoticeKind, string> = { ADD: '추가', CANCEL: '취소' }

// ─────────────────────────────────────────────── 목록 거르기

export interface NoticeFilter {
  status: NoticeStatus | ''
  kind: NoticeKind | ''
  from: string
  to: string
  departmentId: string
  grade: string
  query: string
}

export function filterNotices(rows: NoticeRow[], f: NoticeFilter): NoticeRow[] {
  const q = f.query.trim()
  return rows.filter((r) => {
    const day = r.at.slice(0, 10)
    return (
      (!f.status || r.status === f.status) &&
      (!f.kind || r.kind === f.kind) &&
      (!f.from || day >= f.from) &&
      (!f.to || day <= f.to) &&
      (!f.departmentId || r.departmentId === Number(f.departmentId)) &&
      (!f.grade || r.grade === Number(f.grade)) &&
      (!q || r.name.includes(q))
    )
  })
}

// ─────────────────────────────────────────────── 기본 문구

export type Templates = Record<NoticeKind, string>

/** 기본 문구를 저장하는 `app_setting` 열쇠. 빈 값이면 아래 기본값을 쓴다. */
export const TEMPLATE_KEY: Templates = {
  ADD: 'notice.template.add',
  CANCEL: 'notice.template.cancel',
}

/** 사용자가 확정한 문구 — 고치지 않는다. */
export const DEFAULT_TEMPLATE: Templates = {
  ADD: '선생님~ [학년]학년 [학급]반 [번호]번 [학생명] 학생 [수강반]반 추가 신청했습니다.',
  CANCEL: '선생님~ [학년]학년 [학급]반 [학생명] 학생 취소했습니다.',
}

/**
 * 문구에 넣을 수 있는 항목. '수강 시작일'은 없다 — 학생별 값이 원본에 없는데
 * 작업공간 시작일을 넣으면 중간에 들어온 학생의 날짜를 잘못 알리게 된다.
 */
const VALUES: Record<string, (d: NoticeDetail) => string> = {
  학년: (d) => String(d.grade),
  학급: (d) => d.classNo,
  번호: (d) => String(d.studentNo),
  학생명: (d) => d.name,
  부서명: (d) => d.deptName,
  수강반: (d) => d.deptClassName,
  강사명: (d) => d.teacher,
  처리일: (d) => dayText(d.at),
  주연락처: (d) => d.phone,
  보조연락처: (d) => d.phone2,
}

export const TOKENS = Object.keys(VALUES)

export type Which = 'main' | 'second'

const PHONE_TOKEN: Record<Which, string> = { main: '주연락처', second: '보조연락처' }
const PHONE_LABEL: Record<Which, string> = { main: '연락처', second: '보조 연락처' }

const TOKEN = /\[([^[\]\n]+)\]/g
/** `[주 연락처]` 처럼 띄어 써도 같은 항목으로 본다 */
const bare = (t: string) => t.replace(/\s/g, '')
const valueOf = (d: NoticeDetail, token: string) => VALUES[token](d).trim()

function dayText(at: string): string {
  const [, m, d] = at.slice(0, 10).split('-')
  return `${Number(m)}월 ${Number(d)}일`
}

/** 알아보지 못하는 항목 — 그대로 남겨 두고 편집 창에서 알린다. */
export function unknownTokens(template: string): string[] {
  const all = [...template.matchAll(TOKEN)].map((m) => m[1])
  return [...new Set(all.filter((t) => !TOKENS.includes(bare(t))))]
}

export function hasPhoneToken(template: string, which: Which): boolean {
  return [...template.matchAll(TOKEN)].some((m) => bare(m[1]) === PHONE_TOKEN[which])
}

/** `A` → `A반`, `A반` → `A반`, `A반(초급)` → 그대로, 빈 값 → 빈 글. */
export function classText(name: string): string {
  const v = name.trim()
  return v === '' || /반(?![가-힣])/.test(v) ? v : `${v}반`
}

/** 앞에 붙은 이름표까지 한 덩어리로 본 연락처 자리 */
const PHONE = String.raw`\[\s*(?:주|보조)\s*연락처\s*\]`
const PHONE_WORDS = String.raw`(?:(?:학부모|보호자|비상|주|보조)\s*)*(?:연락처|전화번호|전화|휴대폰|번호)?\s*[::]?\s*`
const PHONE_CHAIN = new RegExp(
  String.raw`(\s*[(/,·]?\s*)(${PHONE_WORDS})(${PHONE}(?:\s*[/,·]\s*${PHONE})*)(\s*\))?`,
  'g',
)

/** 미등록 연락처의 자리를 이름표째 걷어 낸다. 남은 것이 없으면 줄 전체를 뺀다(`null`). */
function dropEmptyPhones(line: string, d: NoticeDetail): string | null {
  let dropped = false
  const out = line.replace(
    PHONE_CHAIN,
    (whole, open: string, label: string, chain: string, close = '') => {
      const tokens = [...chain.matchAll(TOKEN)].map((m) => m[0])
      const filled = tokens.filter((t) => valueOf(d, bare(t.slice(1, -1))) !== '')
      if (filled.length === tokens.length) return whole
      dropped = true
      if (filled.length > 0) return `${open}${label}${filled.join(' / ')}${close}`
      return open.includes('(') ? '' : close
    },
  )
  if (!dropped) return line
  const rest = out.replace(/^\s*[/,·]\s*/, '')
  return /[\p{L}\p{N}]/u.test(rest) ? rest : null
}

/** 문구의 항목을 실제 값으로 바꾼다. */
export function render(template: string, d: NoticeDetail): string {
  const lines: string[] = []
  for (const raw of template.replace(/\r\n/g, '\n').split('\n')) {
    const line = dropEmptyPhones(raw, d)
    if (line === null) continue
    let emptied = line !== raw
    const out = line.replace(/\[([^[\]\n]+)\](반)?/g, (whole, name: string, 반 = '') => {
      const token = bare(name)
      if (!TOKENS.includes(token)) return whole
      const v = valueOf(d, token)
      if (v === '') emptied = true
      // 'A반' 에 '반' 이 또 붙지 않게, 반이 없으면 '반' 도 남지 않게
      if (반 && (token === '수강반' || token === '학급')) return classText(v)
      return v + 반
    })
    lines.push(emptied ? out.replace(/ {2,}/g, ' ').trim() : out)
  }
  return lines.join('\n')
}

// ─────────────────────────────────────────────── 묶음

export interface NoticeGroup {
  key: string
  /** 창에 보여 줄 대상 — `로봇과학 A반·B반` */
  title: string
  teacher: string
  items: NoticeDetail[]
}

/**
 * 한 사람에게 보낼 것끼리만 묶는다.
 *
 * 강사 번호가 원본에 없다. 그래서 부서명과 강사 이름이 **모두 정확히 같은** 반끼리만
 * 한 묶음으로 보고, 그 밖에는 부서·반마다 나눈다 — 다른 강사에게 학생 연락처가
 * 섞여 나가면 안 된다.
 */
export function groupNotices(items: NoticeDetail[]): NoticeGroup[] {
  const map = new Map<string, NoticeDetail[]>()
  for (const d of items) {
    const key = JSON.stringify(
      d.teacher.trim() === ''
        ? [d.workspaceId, d.departmentId]
        : [d.workspaceId, d.deptName, d.teacher],
    )
    map.set(key, [...(map.get(key) ?? []), d])
  }
  return [...map].map(([key, list]) => {
    const classes = [...new Set(list.map((d) => classText(d.deptClassName)).filter(Boolean))]
    return {
      key,
      title: [list[0].deptName, classes.join('·')].filter(Boolean).join(' '),
      teacher: list[0].teacher.trim(),
      items: list,
    }
  })
}

// ─────────────────────────────────────────────── 연락처

/** 추가·취소마다 어떤 연락처를 넣을지. */
export type PhoneOpts = Record<NoticeKind, Record<Which, boolean>>

export const DEFAULT_PHONES: PhoneOpts = {
  ADD: { main: true, second: false },
  CANCEL: { main: false, second: false },
}

const phoneOf = (d: NoticeDetail, w: Which) => (w === 'main' ? d.phone : d.phone2).trim()

/** 이 연락처를 문구가 이미 넣어 주는가 — 그러면 따로 줄을 더하지 않는다. */
export function phoneInTemplate(g: NoticeGroup, t: Templates, kind: NoticeKind, w: Which): boolean {
  return g.items.length === 1 && hasPhoneToken(t[kind], w)
}

/** 같은 학급에 이름이 같은 다른 학생이 이 묶음에 있는가 */
const hasTwin = (d: NoticeDetail, all: NoticeDetail[]) =>
  all.some(
    (o) =>
      o.studentNo !== d.studentNo &&
      o.grade === d.grade &&
      o.classNo === d.classNo &&
      o.name.trim() === d.name.trim(),
  )

/**
 * 취소 줄에는 번호를 적지 않지만, 동명이인이 함께 있으면 적어야 누구인지 가려진다.
 * 이름 뒤에 적는 것은 같은 학생의 추가 줄과 글이 같아지지 않게 하려는 것이다 —
 * 연락처를 붙일 줄을 글로 찾기 때문이다.
 */
function studentText(d: NoticeDetail, all: NoticeDetail[]): string {
  const at = `${d.grade}학년 ${classText(d.classNo)}`
  if (d.kind === 'ADD') return `${at} ${d.studentNo}번 ${d.name}`
  return `${at} ${d.name}${hasTwin(d, all) ? `(${d.studentNo}번)` : ''}`
}

function batchLine(d: NoticeDetail, all: NoticeDetail[]): string {
  const cls = classText(d.deptClassName)
  return `- ${cls ? `${cls}: ` : ''}${studentText(d, all)} 학생`
}

/** 그 줄이 우리가 넣은 연락처 줄인가. 뒤에 `(어머니)` 를 덧붙인 것도 같은 줄로 본다. */
function isPhoneLine(line: string | undefined, d: NoticeDetail, w: Which): boolean {
  const auto = `${PHONE_LABEL[w]}: ${phoneOf(d, w)}`
  const t = (line ?? '').trim()
  return t.startsWith(auto) && !/^[\d-]/.test(t.slice(auto.length))
}

const isAnyPhoneLine = (line: string | undefined) => /^\s*(보조 )?연락처:/.test(line ?? '')

/** 고친 본문에서 이 학생의 줄을 찾는다. 한 줄로 가려낼 수 없으면 없는 것으로 본다. */
function studentLines(lines: string[], d: NoticeDetail, all: NoticeDetail[]): number[] {
  const auto = batchLine(d, all)
  const same = lines.flatMap((l, i) => (l === auto ? [i] : []))
  if (same.length > 0) return same
  const core = studentText(d, all)
  const near = lines.flatMap((l, i) => {
    const at = l.indexOf(core)
    // '김가명' 을 찾다가 '김가명이' 의 줄을 잡지 않게 다음 글자까지 본다
    return at >= 0 && !/^[\p{L}\p{N}]/u.test(l.slice(at + core.length)) ? [i] : []
  })
  return near.length === 1 ? near : []
}

/** 학생 줄 바로 아래에 이어진 연락처 줄들 가운데 이 연락처의 자리. 없으면 -1 */
function phoneLineUnder(lines: string[], at: number, d: NoticeDetail, w: Which): number {
  for (let i = at + 1; isAnyPhoneLine(lines[i]); i++) if (isPhoneLine(lines[i], d, w)) return i
  return -1
}

/**
 * 지금 본문에 연락처 줄을 더하거나 뺀다. **사람이 고친 나머지 글은 건드리지 않는다.**
 *
 * 묶음 문자에서 학생의 줄을 찾지 못하면 넣지 않고 `missed` 로 알린다 — 엉뚱한 학생
 * 아래에 번호가 붙는 것보다 낫다.
 */
export function setPhone(
  text: string,
  g: NoticeGroup,
  kind: NoticeKind,
  w: Which,
  on: boolean,
): { text: string; missed: string[] } {
  const lines = text.split('\n')
  const missed: string[] = []
  const batch = g.items.length > 1

  for (const d of g.items) {
    if (d.kind !== kind || phoneOf(d, w) === '') continue
    const line = `${batch ? '  ' : ''}${PHONE_LABEL[w]}: ${phoneOf(d, w)}`

    if (!batch) {
      const at = lines.findIndex((l) => isPhoneLine(l, d, w))
      if (!on && at >= 0) lines.splice(at, 1)
      if (on && at < 0) {
        const second = w === 'main' ? lines.findIndex((l) => isPhoneLine(l, d, 'second')) : -1
        lines.splice(second >= 0 ? second : lines.length, 0, line)
      }
      continue
    }

    const mine = studentLines(lines, d, g.items)
    if (on) {
      const at = mine.find((i) => phoneLineUnder(lines, i, d, w) < 0)
      if (mine.length === 0) missed.push(d.name)
      if (at === undefined) continue
      const after = w === 'second' && isPhoneLine(lines[at + 1], d, 'main') ? 2 : 1
      lines.splice(at + after, 0, line)
      continue
    }
    let at = mine.map((i) => phoneLineUnder(lines, i, d, w)).find((i) => i >= 0) ?? -1
    if (at < 0) {
      // 학생 줄을 고치거나 지운 경우 — 다른 학생 줄에 딸린 것은 빼고 찾는다
      const others = new Set(
        g.items
          .filter((o) => o !== d)
          .flatMap((o) => studentLines(lines, o, g.items).map((i) => phoneLineUnder(lines, i, o, w))),
      )
      at = lines.findIndex((l, i) => isPhoneLine(l, d, w) && !others.has(i))
    }
    if (at >= 0) lines.splice(at, 1)
  }
  return { text: lines.join('\n'), missed }
}

// ─────────────────────────────────────────────── 문자 만들기

function batchText(g: NoticeGroup): string {
  const part = (kind: NoticeKind) => {
    const list = g.items.filter((d) => d.kind === kind)
    return list.length ? [`[${NOTICE_KIND[kind]}]`, ...list.map((d) => batchLine(d, g.items)), ''] : []
  }
  return [
    `선생님~ ${g.items[0].deptName} 수강생 변동사항 안내드립니다.`,
    '',
    ...part('CANCEL'),
    ...part('ADD'),
    '확인 부탁드립니다.',
  ].join('\n')
}

/** 고치기 전의 문자. [기본 문구 복원]도 이것을 쓴다. */
export function buildText(g: NoticeGroup, t: Templates, opts: PhoneOpts): string {
  let text = g.items.length === 1 ? render(t[g.items[0].kind], g.items[0]) : batchText(g)
  for (const kind of ['CANCEL', 'ADD'] as const) {
    for (const w of ['main', 'second'] as const) {
      if (opts[kind][w] && !phoneInTemplate(g, t, kind, w)) {
        text = setPhone(text, g, kind, w, true).text
      }
    }
  }
  return text
}

/** 편집 창 미리보기에 쓰는 가명 학생. */
export const SAMPLE: NoticeDetail = {
  id: 0,
  kind: 'ADD',
  at: '2026-09-03 10:00:00',
  status: 'PENDING',
  doneAt: null,
  changed: false,
  workspaceId: 0,
  workspaceName: '',
  startDate: '',
  endDate: '',
  departmentId: 0,
  deptName: '로봇과학',
  deptClassName: 'A반',
  teacher: '박가명',
  grade: 3,
  classNo: '2',
  studentNo: 12,
  name: '김가명',
  phone: '010-0000-0001',
  phone2: '010-0000-0002',
}
