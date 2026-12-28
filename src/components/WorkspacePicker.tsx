/** 비교할 작업공간을 여러 개 고르는 드롭다운. 고르는 즉시 표가 따라온다. */

import { useEffect, useRef, useState } from 'react'

import { Button } from '@/components/ui'
import type { DashWorkspace } from '@/ipc/types'

export function WorkspacePicker({
  candidates,
  picked,
  onPick,
}: {
  candidates: DashWorkspace[]
  picked: number[]
  onPick: (ids: number[]) => void
}) {
  const [open, setOpen] = useState(false)
  const box = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!open) return
    const away = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false)
    }
    const esc = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false)
    }
    window.addEventListener('mousedown', away)
    window.addEventListener('keydown', esc)
    return () => {
      window.removeEventListener('mousedown', away)
      window.removeEventListener('keydown', esc)
    }
  }, [open])

  return (
    <div className="picker" ref={box}>
      <Button aria-expanded={open} onClick={() => setOpen((v) => !v)}>
        비교 작업공간 {picked.length}개 선택 {open ? '▴' : '▾'}
      </Button>
      {open && (
        <div className="picker__panel">
          <div className="picker__head">
            <Button small onClick={() => onPick(candidates.map((w) => w.id))}>
              전체 선택
            </Button>
            <Button small onClick={() => onPick([])}>
              전체 해제
            </Button>
            <span className="hint">
              {picked.length} / {candidates.length}개
            </span>
          </div>
          <div className="picker__list">
            {candidates.map((w) => (
              <label key={w.id} className="picker__item">
                <input
                  type="checkbox"
                  checked={picked.includes(w.id)}
                  onChange={(e) =>
                    onPick(
                      e.target.checked ? [...picked, w.id] : picked.filter((id) => id !== w.id),
                    )
                  }
                />
                <span>{w.name}</span>
                <span className="hint">
                  {w.startDate} ~ {w.endDate}
                </span>
              </label>
            ))}
          </div>
          <div className="hint">현재 작업공간은 늘 함께 표시됩니다.</div>
        </div>
      )}
    </div>
  )
}
