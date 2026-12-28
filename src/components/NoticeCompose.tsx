/**
 * 수강 변동 안내 문자 작성 (v0.1.16).
 *
 * 문자는 프로그램 안에서 만들고 사람이 카카오톡에 붙여 넣는다. **복사해도 안내
 * 상태는 바뀌지 않는다** — 실제로 보냈는지는 사람만 알기 때문이다.
 *
 * 연락처가 든 자료와 만든 문자는 이 창이 떠 있는 동안에만 들고 있다. 질의 저장소에
 * 넣지 않는 것도 그래서다.
 */

import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { useNavigate } from 'react-router-dom'

import { api, errorMessage } from '@/ipc/api'
import type { NoticeDetail, NoticeKind } from '@/ipc/types'
import { copyText } from '@/lib/clipboard'
import { useFeature } from '@/lib/feature'
import {
  buildText,
  DEFAULT_PHONES,
  DEFAULT_TEMPLATE,
  groupNotices,
  NOTICE_KIND,
  NOTICE_STATUS,
  phoneInTemplate,
  SAMPLE,
  setPhone,
  TEMPLATE_KEY,
  TOKENS,
  unknownTokens,
  type NoticeGroup,
  type PhoneOpts,
  type Templates,
  type Which,
} from '@/lib/notice'

import { Modal } from './Modal'
import { useToast } from './Toast'
import { Button, Notice, Tabs } from './ui'

/** 수강 번호를 받아 알림에 붙일 [안내 문자 작성] 단추를 만든다. */
export type NoticeAction = (enrollmentId: number) => {
  label: string
  run: () => void
  keepMs: number
  tag: string
}

/** 추가·취소·복원 직후에 문자 작성 창을 여는 화면이 쓴다. */
export function useNoticeCompose(): { action?: NoticeAction; modal: ReactNode } {
  const toast = useToast()
  const navigate = useNavigate()
  const { on } = useFeature('enrollNotice')
  const [ids, setIds] = useState<number[] | null>(null)

  // 알림은 화면을 옮겨도 남는다. 그때 누르면 안내 화면에서 창을 연다
  const here = useRef(false)
  useEffect(() => {
    here.current = true
    return () => {
      here.current = false
    }
  }, [])

  async function open(found: Promise<number | null>) {
    try {
      const id = await found
      if (id === null) toast.warn('안내 기록을 찾지 못했습니다.')
      else if (here.current) setIds([id])
      else navigate('/notices', { state: { compose: [id] } })
    } catch (e) {
      toast.bad(errorMessage(e))
    }
  }

  return {
    action: on
      ? (enrollmentId) => {
          // 누를 때가 아니라 지금 찾는다 — 그사이 다시 추가·취소하면 다른 사건이 열린다
          const found = api.noticeLatest(enrollmentId)
          found.catch(() => {}) // 실패는 눌렀을 때 알린다
          return {
            label: '안내 문자 작성',
            run: () => void open(found),
            keepMs: 10_000,
            tag: 'enrollNotice',
          }
        }
      : undefined,
    modal: ids && <NoticeComposeModal ids={ids} onClose={() => setIds(null)} />,
  }
}

interface Draft {
  text: string
  phones: PhoneOpts
  /** 본문에서 줄을 찾지 못해 연락처를 넣지 못한 학생 */
  missed: string[]
}

const KINDS: NoticeKind[] = ['CANCEL', 'ADD']
const WHICH: Which[] = ['main', 'second']

const phoneOf = (d: NoticeDetail, w: Which) => (w === 'main' ? d.phone : d.phone2).trim()

async function loadTemplates(): Promise<Templates> {
  const [add, cancel] = await Promise.all([
    api.getSetting(TEMPLATE_KEY.ADD),
    api.getSetting(TEMPLATE_KEY.CANCEL),
  ])
  return { ADD: add || DEFAULT_TEMPLATE.ADD, CANCEL: cancel || DEFAULT_TEMPLATE.CANCEL }
}

export function NoticeComposeModal({ ids, onClose }: { ids: number[]; onClose: () => void }) {
  const toast = useToast()
  const qc = useQueryClient()
  const [groups, setGroups] = useState<NoticeGroup[] | null>(null)
  const [templates, setTemplates] = useState<Templates>(DEFAULT_TEMPLATE)
  const [drafts, setDrafts] = useState<Record<string, Draft>>({})
  const [done, setDone] = useState<string[]>([])
  const [editing, setEditing] = useState(false)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    let alive = true
    Promise.all([api.noticeCompose(ids), loadTemplates()])
      .then(([rows, t]) => {
        if (!alive) return
        const g = groupNotices(rows)
        setTemplates(t)
        setDrafts(
          Object.fromEntries(
            g.map((x) => [
              x.key,
              { text: buildText(x, t, DEFAULT_PHONES), phones: DEFAULT_PHONES, missed: [] },
            ]),
          ),
        )
        setDone(g.filter((x) => x.items.every((d) => d.status === 'DONE')).map((x) => x.key))
        setGroups(g)
      })
      .catch((e) => alive && setError(errorMessage(e)))
    return () => {
      alive = false
    }
  }, [ids])

  const put = (key: string, next: Partial<Draft>) =>
    setDrafts((prev) => ({ ...prev, [key]: { ...prev[key], ...next } }))

  function togglePhone(g: NoticeGroup, kind: NoticeKind, w: Which, on: boolean) {
    const cur = drafts[g.key]
    const r = setPhone(cur.text, g, kind, w, on)
    put(g.key, {
      text: r.text,
      missed: r.missed,
      phones: { ...cur.phones, [kind]: { ...cur.phones[kind], [w]: on } },
    })
  }

  /** 기본 문구를 바꾸면 아직 손대지 않은 문자만 새 문구로 다시 만든다. */
  function applyTemplates(next: Templates) {
    setDrafts((prev) =>
      Object.fromEntries(
        (groups ?? []).map((g) => {
          const cur = prev[g.key]
          const untouched = cur.text === buildText(g, templates, cur.phones)
          return [g.key, untouched ? { ...cur, text: buildText(g, next, cur.phones) } : cur]
        }),
      ),
    )
    setTemplates(next)
    setEditing(false)
  }

  async function copy(text: string) {
    try {
      await copyText(text)
      toast.ok('복사했습니다. 카카오톡에 붙여 넣어 보낸 뒤 [안내 완료 처리]를 눌러 주세요.')
    } catch {
      toast.bad('복사하지 못했습니다. 문자를 직접 골라 Ctrl+C 로 복사해 주세요.')
    }
  }

  async function complete(g: NoticeGroup) {
    try {
      setBusy(true)
      await api.noticeSetStatus(g.items.map((d) => d.id), 'DONE')
      setDone((prev) => [...prev, g.key])
      toast.ok(`${g.items.length}건을 안내 완료로 처리했습니다.`)
      void qc.invalidateQueries({ queryKey: ['notices'] })
    } catch (e) {
      toast.bad(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <>
      <Modal
        wide
        title="안내 문자 작성"
        // 위에 뜬 기본 문구 창의 Esc 가 이 창까지 닫아 고친 글을 잃지 않게
        onClose={() => !editing && onClose()}
        footer={
          <>
            <Button onClick={() => setEditing(true)} disabled={!groups}>
              기본 문구 설정
            </Button>
            <span style={{ flex: 1 }} />
            <Button onClick={onClose}>닫기</Button>
          </>
        }
      >
        {error && <Notice tone="bad">{error}</Notice>}
        {!groups && !error && <div className="hint">불러오는 중…</div>}
        {groups?.length === 0 && <div className="hint">안내할 기록이 없습니다.</div>}
        {groups && groups.length > 1 && (
          <Notice tone="info">
            받는 분이 다를 수 있어 문자를 {groups.length}개로 나눴습니다. 부서명과 강사 이름이
            모두 같은 반만 한 문자로 묶습니다.
          </Notice>
        )}
        {groups?.map((g) => (
          <GroupCard
            key={g.key}
            group={g}
            draft={drafts[g.key]}
            templates={templates}
            done={done.includes(g.key)}
            busy={busy}
            onText={(text) => put(g.key, { text })}
            onPhone={(kind, w, on) => togglePhone(g, kind, w, on)}
            onReset={() =>
              put(g.key, { text: buildText(g, templates, drafts[g.key].phones), missed: [] })
            }
            onCopy={() => void copy(drafts[g.key].text)}
            onDone={() => void complete(g)}
          />
        ))}
        {groups && groups.length > 0 && (
          <div className="hint" style={{ marginTop: 10 }}>
            복사만으로는 완료되지 않습니다. 완료 일시에는 문자를 보낸 시각이 아니라 [안내 완료
            처리]를 누른 시각이 남습니다. 만든 문자는 저장하지 않으니 창을 닫으면 사라집니다.
          </div>
        )}
      </Modal>
      {editing && (
        <TemplateModal value={templates} onClose={() => setEditing(false)} onSaved={applyTemplates} />
      )}
    </>
  )
}

function GroupCard({
  group: g,
  draft,
  templates,
  done,
  busy,
  onText,
  onPhone,
  onReset,
  onCopy,
  onDone,
}: {
  group: NoticeGroup
  draft: Draft
  templates: Templates
  done: boolean
  busy: boolean
  onText: (v: string) => void
  onPhone: (kind: NoticeKind, w: Which, on: boolean) => void
  onReset: () => void
  onCopy: () => void
  onDone: () => void
}) {
  const kinds = KINDS.filter((k) => g.items.some((d) => d.kind === k))
  const changed = g.items.filter((d) => d.changed)

  // 직접 고친 줄에 번호가 섞여 있으면 체크를 풀어도 남는다 — 모르고 보내지 않게 알린다
  const wanted = (d: NoticeDetail, w: Which) =>
    draft.phones[d.kind][w] || phoneInTemplate(g, templates, d.kind, w)
  const every = g.items.flatMap((d) => WHICH.map((w) => ({ phone: phoneOf(d, w), on: wanted(d, w) })))
  const allowed = new Set(every.filter((p) => p.on).map((p) => p.phone))
  const left = every.some((p) => p.phone && !allowed.has(p.phone) && draft.text.includes(p.phone))

  return (
    <section
      style={{
        border: '1px solid var(--gray-200)',
        borderRadius: 8,
        padding: 12,
        marginTop: 10,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 6 }}>
        <b>{g.title}</b>
        <span className="hint">{g.teacher ? `${g.teacher} 강사` : '강사 미등록'}</span>
        <span style={{ flex: 1 }} />
        {done && <span className="tag tag--free">{NOTICE_STATUS.DONE}</span>}
      </div>

      <div style={{ display: 'flex', flexWrap: 'wrap', gap: '4px 14px', marginBottom: 8 }}>
        {g.items.map((d) => (
          <span key={d.id}>
            <span className={`tag ${d.kind === 'ADD' ? 'tag--voucher' : 'tag--plain'}`}>
              {NOTICE_KIND[d.kind]}
            </span>{' '}
            {d.grade}학년 {d.classNo}반 {d.studentNo}번 {d.name}
            {d.changed && (
              <span className="tag tag--warn" style={{ marginLeft: 4 }}>
                변경됨
              </span>
            )}
          </span>
        ))}
      </div>

      {changed.length > 0 && (
        <Notice tone="warn">
          이 기록 뒤에 수강 상태가 다시 바뀌었습니다. 보내기 전에 지금 수강 중인지 확인해 주세요.
        </Notice>
      )}

      <div style={{ display: 'flex', flexWrap: 'wrap', gap: '4px 16px', margin: '8px 0' }}>
        {kinds.flatMap((kind) =>
          WHICH.map((w) => {
            const list = g.items.filter((d) => d.kind === kind)
            const have = list.filter((d) => phoneOf(d, w) !== '').length
            const fixed = phoneInTemplate(g, templates, kind, w)
            const label = w === 'main' ? '주 연락처 포함' : '보조 연락처 포함'
            return (
              <label key={kind + w} style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                <input
                  type="checkbox"
                  checked={have > 0 && (fixed || draft.phones[kind][w])}
                  disabled={have === 0 || fixed}
                  onChange={(e) => onPhone(kind, w, e.target.checked)}
                />
                <span>
                  {kinds.length > 1 && `${NOTICE_KIND[kind]} 학생 `}
                  {label}
                  <span className="hint">
                    {fixed
                      ? ' (기본 문구에 들어 있음)'
                      : have === 0
                        ? ' (미등록)'
                        : have < list.length
                          ? ` (${list.length - have}명 미등록)`
                          : ''}
                  </span>
                </span>
              </label>
            )
          }),
        )}
      </div>

      <textarea
        className="input"
        aria-label={`${g.title} 안내 문자`}
        spellCheck={false}
        rows={Math.min(16, Math.max(4, draft.text.split('\n').length + 1))}
        style={{ width: '100%', height: 'auto', padding: 9, lineHeight: 1.6, resize: 'vertical' }}
        value={draft.text}
        onChange={(e) => onText(e.target.value)}
      />

      {draft.missed.length > 0 && (
        <Notice tone="warn">
          본문에서 {draft.missed.join(' · ')} 학생의 줄을 찾지 못해 연락처를 넣지 못했습니다.
          필요하면 직접 적거나 [기본 문구 복원]을 눌러 주세요.
        </Notice>
      )}
      {left && (
        <Notice tone="warn">
          포함하지 않기로 한 연락처가 본문에 남아 있습니다. 보내기 전에 확인해 주세요.
        </Notice>
      )}

      <div className="toolbar" style={{ marginTop: 8 }}>
        <Button small onClick={onReset}>
          기본 문구 복원
        </Button>
        <span className="toolbar__spacer" />
        <Button small variant="primary" disabled={draft.text.trim() === ''} onClick={onCopy}>
          안내 문자 복사
        </Button>
        <Button small disabled={done || busy} onClick={onDone}>
          {done ? '완료 처리됨' : '안내 완료 처리'}
        </Button>
      </div>
    </section>
  )
}

/** 기본 문구 설정. 여기서 저장한 것만 다음 문자에 쓰인다. */
function TemplateModal({
  value,
  onClose,
  onSaved,
}: {
  value: Templates
  onClose: () => void
  onSaved: (t: Templates) => void
}) {
  const toast = useToast()
  const [kind, setKind] = useState<NoticeKind>('ADD')
  const [draft, setDraft] = useState(value)
  const [busy, setBusy] = useState(false)
  const area = useRef<HTMLTextAreaElement>(null)

  const text = draft[kind]
  const unknown = unknownTokens(text)
  const preview = (over: Partial<NoticeDetail>) =>
    buildText(groupNotices([{ ...SAMPLE, kind, ...over }])[0], draft, DEFAULT_PHONES)

  function insert(token: string) {
    const el = area.current
    const from = el?.selectionStart ?? text.length
    const to = el?.selectionEnd ?? text.length
    const piece = `[${token}]`
    setDraft({ ...draft, [kind]: text.slice(0, from) + piece + text.slice(to) })
    // 값이 그려진 뒤에 커서를 넣은 항목 뒤로 옮긴다
    requestAnimationFrame(() => {
      el?.focus()
      el?.setSelectionRange(from + piece.length, from + piece.length)
    })
  }

  async function save() {
    try {
      setBusy(true)
      for (const k of KINDS) {
        // 기본값 그대로면 비워 둔다 — '저장한 문구 없음'과 같은 뜻이다
        if (draft[k] !== value[k]) {
          await api.setSetting(TEMPLATE_KEY[k], draft[k] === DEFAULT_TEMPLATE[k] ? '' : draft[k])
        }
      }
      toast.ok('기본 문구를 저장했습니다.')
      onSaved(draft)
    } catch (e) {
      toast.bad(errorMessage(e))
      setBusy(false)
    }
  }

  return (
    <Modal
      wide
      title="기본 문구 설정"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>취소</Button>
          <Button
            variant="primary"
            disabled={busy || KINDS.some((k) => draft[k].trim() === '')}
            onClick={() => void save()}
          >
            {busy ? '저장 중…' : '저장'}
          </Button>
        </>
      }
    >
      <Tabs
        tabs={[
          { key: 'ADD', label: '추가 안내' },
          { key: 'CANCEL', label: '취소 안내' },
        ]}
        value={kind}
        onChange={setKind}
      />
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, marginBottom: 8 }}>
        {TOKENS.map((t) => (
          <Button key={t} small onClick={() => insert(t)}>
            [{t}]
          </Button>
        ))}
      </div>
      <textarea
        ref={area}
        className="input"
        aria-label="기본 문구"
        spellCheck={false}
        rows={5}
        style={{ width: '100%', height: 'auto', padding: 9, lineHeight: 1.6, resize: 'vertical' }}
        value={text}
        onChange={(e) => setDraft({ ...draft, [kind]: e.target.value })}
      />
      <div className="toolbar" style={{ marginTop: 6 }}>
        <span className="hint">
          학급은 학교 반, 수강반은 방과후 부서의 반입니다. 여러 명을 한 문자로 묶을 때는 정해진
          목록 모양을 씁니다.
        </span>
        <span className="toolbar__spacer" />
        <Button small onClick={() => setDraft({ ...draft, [kind]: DEFAULT_TEMPLATE[kind] })}>
          기본 양식 복원
        </Button>
      </div>
      {unknown.length > 0 && (
        <Notice tone="warn">
          {unknown.map((t) => `[${t}]`).join(' ')} — 넣을 수 없는 항목이라 문자에 글자 그대로
          나옵니다.
        </Notice>
      )}

      <div className="field__label" style={{ marginTop: 14 }}>
        미리보기 (가명)
      </div>
      <Preview text={preview({})} />
      <div className="hint" style={{ marginTop: 8 }}>
        수강반이 없는 부서 · 연락처 미등록 학생
      </div>
      <Preview text={preview({ deptClassName: '', phone: '', phone2: '' })} />
    </Modal>
  )
}

function Preview({ text }: { text: string }) {
  return (
    <div
      style={{
        whiteSpace: 'pre-wrap',
        lineHeight: 1.6,
        padding: 10,
        marginTop: 4,
        borderRadius: 8,
        background: 'var(--gray-100)',
      }}
    >
      {text}
    </div>
  )
}
