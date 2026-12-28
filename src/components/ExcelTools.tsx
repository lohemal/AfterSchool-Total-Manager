/**
 * Excel 양식 받기 / 업로드 / 내려받기 묶음.
 *
 * 업로드는 두 단계다 — 미리보기에서 **정상 · 오류 · 경고**를 보여 주고,
 * 사용자가 확인한 뒤에야 저장한다. 오류가 있는 줄 때문에 정상 줄까지
 * 버리지 않는다 (요구사항 §28).
 */

import { open } from '@tauri-apps/plugin-dialog'
import { useState } from 'react'
import { useNavigate } from 'react-router-dom'

import { api, errorMessage } from '@/ipc/api'
import type {
  EnrollmentFilter,
  ImportKind,
  ImportPreview,
  ProgramCode,
  RowIssue,
  StudentFilter,
} from '@/ipc/types'

import { useFeature } from '@/lib/feature'
import { saveExport } from '@/lib/saveFile'

import { Modal } from './Modal'
import { useToast } from './Toast'
import { Button } from './ui'

export function ExcelTools({
  kind,
  yearId,
  workspaceId,
  program,
  filter,
  enrollmentFilter,
  disabled,
  onDone,
}: {
  kind: ImportKind
  yearId: number
  workspaceId?: number | null
  program?: ProgramCode
  filter?: StudentFilter
  enrollmentFilter?: EnrollmentFilter
  disabled?: boolean
  onDone: () => void
}) {
  const toast = useToast()
  const [preview, setPreview] = useState<ImportPreview | null>(null)
  const [busy, setBusy] = useState(false)
  // 운영 중 명단 변경일 때만 안내 대상으로 올릴지 묻는다 (v0.1.16)
  const navigate = useNavigate()
  const noticeOn = useFeature('enrollNotice').on
  const [askNotice, setAskNotice] = useState(false)
  const [notify, setNotify] = useState(false)
  // 개인정보라 기억하지 않는다 — 화면을 열 때마다 미포함에서 시작한다
  const [withContact, setWithContact] = useState(false)

  async function template() {
    await saveExport(() => api.excelTemplate(kind), toast)
  }

  async function pick() {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: 'Excel 파일', extensions: ['xlsx', 'xls', 'xlsm'] }],
      })
      if (typeof path !== 'string') return
      setBusy(true)
      const p = await api.excelPreview({ kind, path, yearId, workspaceId, program })
      // 수강 자료가 하나도 없으면 최초 명단이므로 묻지 않는다
      const running =
        kind === 'enrollments' && noticeOn && workspaceId
          ? (await api.enrollmentPage(workspaceId, { status: 'ACTIVE' }, [], 1, 1)).total > 0
          : false
      setAskNotice(running)
      setNotify(false)
      setPreview(p)
    } catch (e) {
      toast.bad(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }

  async function commit() {
    if (!preview) return
    try {
      setBusy(true)
      const r = await api.excelCommit(
        preview.token,
        yearId,
        workspaceId,
        askNotice && notify,
      )
      setPreview(null)
      toast.ok(
        `새로 ${r.added}건, 갱신 ${r.updated}건을 저장했습니다.`,
        askNotice && notify && r.added > 0
          ? { label: '수강 변동 안내 보기', run: () => navigate('/notices'), keepMs: 10_000 }
          : undefined,
      )
      onDone()
    } catch (e) {
      toast.bad(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }

  async function download() {
    await saveExport(
      () => api.excelExport({
          kind,
          yearId,
          workspaceId,
          program,
          filter,
          enrollmentFilter,
          withContact: kind === 'students' && withContact,
        }),
      toast,
      (r) => `${r.rows}건`,
    )
  }

  async function downloadIssues(issues: RowIssue[]) {
    if (!preview) return
    await saveExport(() => api.excelExportIssues(issues, preview.headers), toast)
  }

  return (
    <>
      <Button onClick={template} disabled={disabled}>
        업로드 양식 받기
      </Button>
      <Button onClick={pick} disabled={disabled || busy}>
        {busy && !preview ? '읽는 중…' : 'Excel 업로드'}
      </Button>
      <Button onClick={download} disabled={disabled}>
        Excel 내려받기
      </Button>
      {kind === 'students' && (
        <label
          style={{ display: 'inline-flex', alignItems: 'center', gap: 6, cursor: 'pointer' }}
          title="체크하면 내려받는 파일에 주 연락처 · 보조 연락처가 들어갑니다"
        >
          <input
            type="checkbox"
            checked={withContact}
            disabled={disabled}
            onChange={(e) => setWithContact(e.target.checked)}
          />
          연락처 포함
        </label>
      )}

      {preview && (
        <Modal
          wide
          title="업로드 확인"
          onClose={() => setPreview(null)}
          footer={
            <>
              <Button onClick={() => setPreview(null)} disabled={busy}>
                취소
              </Button>
              <Button
                variant="primary"
                onClick={commit}
                disabled={busy || preview.okCount === 0}
              >
                {busy ? '저장 중…' : `정상 ${preview.okCount}건 저장`}
              </Button>
            </>
          }
        >
          <div className="hint" style={{ marginBottom: 10 }}>
            <b>{preview.fileName}</b> — 모두 {preview.total}건을 읽었습니다.
          </div>

          <div className="stat" style={{ marginBottom: 14 }}>
            <div className="stat__item">
              <div className="stat__label">저장할 줄</div>
              <div className="stat__value">{preview.okCount.toLocaleString('ko-KR')}</div>
            </div>
            <div className="stat__item">
              <div className="stat__label">오류 (저장하지 않음)</div>
              <div className="stat__value" style={{ color: preview.errors.length ? 'var(--red-600)' : undefined }}>
                {preview.errors.length.toLocaleString('ko-KR')}
              </div>
            </div>
            <div className="stat__item">
              <div className="stat__label">경고 (저장은 됨)</div>
              <div className="stat__value" style={{ color: preview.warnings.length ? 'var(--amber-600)' : undefined }}>
                {preview.warnings.length.toLocaleString('ko-KR')}
              </div>
            </div>
          </div>

          {askNotice && (
            <div style={{ marginBottom: 14 }}>
              <label style={{ display: 'flex', alignItems: 'center', gap: 8, cursor: 'pointer' }}>
                <input
                  type="checkbox"
                  checked={notify}
                  onChange={(e) => setNotify(e.target.checked)}
                />
                <b>운영 중 변동으로 안내 대상에 등록</b>
              </label>
              <div className="hint" style={{ marginTop: 4 }}>
                새로 추가되는 학생이 [수강 변동 안내]에 '미안내'로 올라갑니다. 처음 명단을 나눠
                올리는 것인지 운영 중 추가인지 프로그램이 구별할 수 없어 기본은 꺼 두었습니다.
              </div>
            </div>
          )}

          {preview.contact && (
            <div className="hint" style={{ marginBottom: 14, lineHeight: 1.7 }}>
              연락처 반영 <b>{preview.contact.apply}명</b> · 검토 필요{' '}
              <b>{preview.contact.review}명</b>
              {preview.contact.review > 0 && ' (읽지 못한 연락처만 빼고 저장합니다)'}
              <br />
              연락처 열이 없거나 빈 칸이면 저장된 연락처를 그대로 둡니다.
              {preview.contact.renamed > 0 && (
                <div style={{ color: 'var(--amber-600)' }}>
                  이름이 달라지는 학생 <b>{preview.contact.renamed}명</b> — 전에 저장한 연락처가
                  남으므로 확인이 필요합니다.
                </div>
              )}
            </div>
          )}

          {preview.errors.length > 0 && (
            <IssueTable
              tone="bad"
              title="이 줄은 저장하지 않습니다"
              issues={preview.errors}
              headers={preview.headers}
              onDownload={() => downloadIssues(preview.errors)}
            />
          )}

          {preview.warnings.length > 0 && (
            <IssueTable
              tone="warn"
              title="저장은 되지만 확인이 필요합니다"
              issues={preview.warnings}
              headers={preview.headers}
              onDownload={() => downloadIssues(preview.warnings)}
            />
          )}

          {preview.preview.length > 0 && (
            <>
              <div className="card__title" style={{ margin: '14px 0 6px' }}>
                미리보기 (앞 {preview.preview.length}줄)
              </div>
              <div className="tableWrap" style={{ maxHeight: 220, border: '1px solid var(--gray-200)' }}>
                <table className="table">
                  <thead>
                    <tr>
                      {preview.headers.map((h, i) => (
                        <th key={i}>{h}</th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {preview.preview.map((row, i) => (
                      <tr key={i}>
                        {preview.headers.map((_, c) => (
                          <td key={c}>{row[c] ?? ''}</td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </>
          )}
        </Modal>
      )}
    </>
  )
}

function IssueTable({
  tone,
  title,
  issues,
  headers,
  onDownload,
}: {
  tone: 'bad' | 'warn'
  title: string
  issues: RowIssue[]
  headers: string[]
  onDownload: () => void
}) {
  const shown = issues.slice(0, 50)
  return (
    <div style={{ marginBottom: 14 }}>
      <div className={`notice notice--${tone}`} style={{ marginBottom: 6 }}>
        <span aria-hidden>{tone === 'bad' ? '✕' : '⚠'}</span>
        <div>
          {title} — {issues.length}건
          {issues.length > shown.length && ` (아래에는 ${shown.length}건만 보입니다)`}
        </div>
        <div className="notice__actions">
          <Button small onClick={onDownload}>
            목록 내려받기
          </Button>
        </div>
      </div>
      <div className="tableWrap" style={{ maxHeight: 200, border: '1px solid var(--gray-200)' }}>
        <table className="table">
          <thead>
            <tr>
              <th style={{ width: 48 }}>행</th>
              {headers.map((h, i) => (
                <th key={i}>{h}</th>
              ))}
              <th className="left">사유</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((it, i) => (
              <tr key={i}>
                <td className="muted">{it.row}</td>
                {headers.map((_, c) => (
                  <td key={c}>{it.cells[c] ?? ''}</td>
                ))}
                <td className="left" style={{ color: tone === 'bad' ? 'var(--red-600)' : 'var(--amber-600)' }}>
                  {it.reason}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  )
}
