/** 왼쪽 고정 Sidebar + 상단 학년도·작업공간 표시 (요구사항 §35). */

import { useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { NavLink, Outlet, useLocation } from 'react-router-dom'

import { api } from '@/ipc/api'
import { useFeature } from '@/lib/feature'
import {
  canShow,
  GROUPS,
  groupOf,
  load,
  type NavItem,
  reveal,
  setAll,
  shownItems,
  store,
  TOP,
} from '@/lib/nav'
import { useApp } from '@/lib/useApp'

import { Select } from './ui'

export function AppShell() {
  const app = useApp()

  // 추가징수·환불 관리에서 확인해야 할 것이 몇 건인지. **화면 필터와 무관한 전체**다
  // — 걸러 놓은 바깥에 확인할 것이 있는데 0이면 그것을 영영 못 본다.
  const needs = useQuery({
    queryKey: ['adjustment-needs-check', app.workspaceId],
    queryFn: () => api.adjustmentNeedsCheck(app.workspaceId!),
    enabled: app.workspaceId !== null,
  })
  const needsCheck = needs.data ?? 0

  // 쓰지 않기로 한 기능은 메뉴에서 뺀다 (설정 › 시스템 설정 › 일반 설정)
  const on = {
    enrollNotice: useFeature('enrollNotice').on,
    dreamPayment: useFeature('dreamPayment').on,
    customFee: useFeature('customFee').on,
  }

  // 메뉴 접기·펼치기 (v0.1.15). 마지막 상태를 이 PC 에 기억한다.
  const { pathname } = useLocation()
  const [open, setOpen] = useState(load)
  useEffect(() => store(open), [open])
  // 바로가기로 옮겨 오면 그 메뉴의 그룹만 펼친다. 주소가 바뀔 때만 보므로, 사람이 지금
  // 화면의 그룹을 접는 것은 막지 않는다. 숨긴 기능의 주소는 곧 대시보드로 가므로 펼치지 않는다.
  const canSee = canShow(pathname, on)
  useEffect(() => {
    if (canSee) setOpen((s) => reveal(s, pathname))
  }, [pathname, canSee])
  const here = groupOf(pathname)
  const allOpen = GROUPS.every((g) => open[g.key])

  const link = (it: NavItem) => (
    <NavLink
      key={it.to}
      to={it.to}
      end={it.to === '/'}
      className={({ isActive }) => (isActive ? 'sidebar__link sidebar__link--on' : 'sidebar__link')}
    >
      {it.label}
      {it.badge === 'adjustment' && needsCheck > 0 && (
        <span
          className="tag tag--warn"
          style={{ marginLeft: 6, padding: '0 6px' }}
          title="금액이 달라져 확인이 필요한 내역"
        >
          ● {needsCheck}
        </span>
      )}
    </NavLink>
  )

  return (
    <div className="shell">
      <nav className="sidebar">
        <div className="sidebar__brand">
          방과후 통합 매니저
          <small>{app.year ? app.year.name : '학년도 없음'}</small>
        </div>

        <div className="sidebar__menu">
          <div className="sidebar__top">
            {TOP.map(link)}
            <button
              type="button"
              className="sidebar__all"
              onClick={() => setOpen(setAll(!allOpen))}
            >
              {allOpen ? '모두 접기' : '모두 펼치기'}
            </button>
          </div>

          {GROUPS.map((g) => {
            const unfolded = open[g.key]
            // 접힌 그룹 안에 지금 화면이나 확인할 것이 있으면 제목에서 알린다
            const hidden = !unfolded && here === g.key
            const alert = !unfolded && needsCheck > 0 && g.items.some((i) => i.badge === 'adjustment')
            return (
              <div className="sidebar__group" key={g.key}>
                <button
                  type="button"
                  className={hidden ? 'sidebar__toggle sidebar__toggle--here' : 'sidebar__toggle'}
                  aria-expanded={unfolded}
                  title={hidden ? '지금 보는 화면이 이 안에 있습니다' : undefined}
                  onClick={() => setOpen((s) => ({ ...s, [g.key]: !s[g.key] }))}
                >
                  {g.label}
                  {alert && (
                    <span className="tag tag--warn" style={{ marginLeft: 6, padding: '0 6px' }}>
                      ● {needsCheck}
                    </span>
                  )}
                  <span className="sidebar__arrow" aria-hidden>
                    {unfolded ? '▾' : '▸'}
                  </span>
                </button>
                {unfolded && shownItems(g.items, on).map(link)}
              </div>
            )
          })}
        </div>
      </nav>

      <div className="main">
        <header className="topbar">
          <span className="topbar__year">{app.year ? app.year.name : '학년도를 만들어 주세요'}</span>

          {app.boot.years.length > 1 && (
            <Select
              value={app.year?.id ?? ''}
              onChange={(e) => app.setYear(Number(e.target.value))}
              style={{ width: 130 }}
              aria-label="학년도 선택"
            >
              {app.boot.years.map((y) => (
                <option key={y.id} value={y.id}>
                  {y.name}
                </option>
              ))}
            </Select>
          )}

          {app.workspaces.length > 0 ? (
            <div className="topbar__ws">
              <Select
                value={app.workspaceId ?? ''}
                onChange={(e) => app.setWorkspace(Number(e.target.value))}
                style={{ width: 170, height: 26 }}
                aria-label="작업공간 선택"
              >
                {app.workspaces.map((w) => (
                  <option key={w.id} value={w.id}>
                    {w.name}
                  </option>
                ))}
              </Select>
              {app.workspace && (
                <span className="topbar__wsDate">
                  {app.workspace.startDate} ~ {app.workspace.endDate}
                </span>
              )}
            </div>
          ) : (
            <span className="hint">작업공간이 없습니다 — [작업공간]에서 만들어 주세요.</span>
          )}

          <span className="topbar__spacer" />
        </header>

        <Outlet />
      </div>
    </div>
  )
}
