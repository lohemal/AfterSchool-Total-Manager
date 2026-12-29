/**
 * 부서 창의 '수강료 계산' 칸 (v0.1.15).
 *
 * 항목마다 수기 입력 / 자동 계산을 고른다. 자동이면 `단가 × 실제 횟수 또는 차시` 이고,
 * 횟수와 차시는 서버가 작업공간 기간 · 수업 요일 · 휴업일로 센다(맞춤형 강사료와 같은 셈).
 * 화면에서 따로 셈하지 않는다.
 *
 * 계산 결과는 **[계산 결과를 기준금액으로]** 가 켜져 있을 때만 저장된다. 강사명만 고치려고
 * 연 창에서 금액이 저절로 바뀌지 않게, 계산 설정을 손댔을 때만 저절로 켜진다.
 */

import type { CostItem, DeptCalc, Fee, FeeSetting, FeeUnit } from '@/ipc/types'
import { DAY_ORDER, parseDays, won } from '@/lib/format'
import { useFeature } from '@/lib/feature'
import { UNIT_LABEL } from '@/lib/feeRule'

import { MoneyInput, Notice, Select } from './ui'

export function FeeRuleEditor({
  items,
  days,
  onDays,
  setting,
  onSetting,
  fees,
  onFee,
  calc,
  applyCalc,
  onApplyCalc,
}: {
  items: CostItem[]
  days: string
  onDays: (v: string) => void
  setting: FeeSetting
  onSetting: (s: FeeSetting) => void
  fees: Fee[]
  onFee: (code: string, amount: number) => void
  calc: DeptCalc | undefined
  applyCalc: boolean
  onApplyCalc: (v: boolean) => void
}) {
  const customFee = useFeature('customFee')
  const picked = parseDays(days)
  const auto = setting.rules.length > 0
  const sessionsOf = (d: string) => setting.daySessions.find((x) => x.day === d)?.sessions ?? 0

  const setSessions = (day: string, n: number) =>
    onSetting({
      ...setting,
      daySessions: [
        ...setting.daySessions.filter((x) => x.day !== day),
        ...(n > 0 ? [{ day, sessions: Math.min(20, n) }] : []),
      ],
    })
  const toggleDay = (d: string) =>
    onDays([...DAY_ORDER].filter((x) => (x === d ? !picked.includes(x) : picked.includes(x))).join(','))

  const setRule = (code: string, unit: FeeUnit | null, unitPrice: number) =>
    onSetting({
      ...setting,
      rules: [
        ...setting.rules.filter((r) => r.itemCode !== code),
        ...(unit ? [{ itemCode: code, unit, unitPrice }] : []),
      ],
    })

  const total = items.reduce((s, it) => {
    const c = calc?.items.find((x) => x.itemCode === it.code)
    const cur = fees.find((f) => f.itemCode === it.code)?.amount ?? 0
    return s + (applyCalc && c?.calculated != null ? c.calculated : cur)
  }, 0)

  return (
    <>
      <div className="card__title" style={{ marginBottom: 8 }}>
        기준 수강료
      </div>

      {auto && (
        <div className="formRow">
          <label className="field__label">수업 요일 · 1회 차시</label>
          <div>
            <div className="inlineRow" style={{ flexWrap: 'wrap' }}>
              {[...DAY_ORDER].map((d) => (
                <span key={d} className="inlineRow" style={{ gap: 4, marginRight: 6 }}>
                  <label className="checkItem">
                    <input type="checkbox" checked={picked.includes(d)} onChange={() => toggleDay(d)} />
                    {d}
                  </label>
                  {picked.includes(d) && (
                    <input
                      className="input input--num"
                      type="number"
                      min={1}
                      max={20}
                      aria-label={`${d}요일 차시`}
                      style={{ width: 52 }}
                      value={sessionsOf(d) || ''}
                      placeholder="차시"
                      onChange={(e) => setSessions(d, Math.max(0, Math.trunc(Number(e.target.value)) || 0))}
                    />
                  )}
                </span>
              ))}
            </div>
            {calc && !calc.problem && (
              <div className="hint" style={{ marginTop: 6 }}>
                실제 수업 <b>{calc.classes}회</b> · 총 <b>{calc.sessions}차시</b> (예정 {calc.plannedDays}회
                {calc.closedDays > 0 && ` · 휴업·휴강 ${calc.closedDays}회`}
                {calc.extraDays > 0 && ` · 보강 ${calc.extraDays}회`})
              </div>
            )}
            {calc?.problem && (
              <div style={{ marginTop: 6, color: 'var(--red-600)' }}>{calc.problem}</div>
            )}
          </div>
        </div>
      )}

      <div className="tableWrap">
        <table className="table">
          <thead>
            <tr>
              <th style={{ width: 80 }}>항목</th>
              <th style={{ width: 170 }}>계산 방식</th>
              <th className="num" style={{ width: 130 }}>
                단가
              </th>
              <th className="num" style={{ width: 130 }}>
                기준금액
              </th>
              <th className="left">계산 결과</th>
            </tr>
          </thead>
          <tbody>
            {items.map((it) => {
              const rule = setting.rules.find((r) => r.itemCode === it.code)
              const c = calc?.items.find((x) => x.itemCode === it.code)
              const cur = fees.find((f) => f.itemCode === it.code)?.amount ?? 0
              const next = applyCalc && c?.calculated != null ? c.calculated : cur
              return (
                <tr key={it.code}>
                  <td>{it.name}</td>
                  <td>
                    <Select
                      aria-label={`${it.name} 계산 방식`}
                      value={rule?.unit ?? ''}
                      onChange={(e) =>
                        setRule(it.code, (e.target.value || null) as FeeUnit | null, rule?.unitPrice ?? 0)
                      }
                    >
                      <option value="">수기 입력</option>
                      {(Object.keys(UNIT_LABEL) as FeeUnit[]).map((u) => (
                        <option key={u} value={u}>
                          자동 · {UNIT_LABEL[u]}
                        </option>
                      ))}
                    </Select>
                  </td>
                  <td className="num">
                    {rule ? (
                      <MoneyInput
                        aria-label={`${it.name} 단가`}
                        value={rule.unitPrice}
                        onValue={(n) => setRule(it.code, rule.unit, n)}
                      />
                    ) : (
                      <span className="muted">—</span>
                    )}
                  </td>
                  <td className="num">
                    {rule ? (
                      <b>{won(next)}</b>
                    ) : (
                      <MoneyInput
                        aria-label={`${it.name} 금액`}
                        value={cur}
                        onValue={(n) => onFee(it.code, n)}
                      />
                    )}
                  </td>
                  <td className="left">
                    {!rule ? (
                      <span className="muted">—</span>
                    ) : c?.problem ? (
                      <span style={{ color: 'var(--red-600)' }}>{c.problem}</span>
                    ) : c?.calculated != null ? (
                      <>
                        {c.formula}
                        {!applyCalc && c.calculated !== cur && (
                          <span className="tag tag--warn" style={{ marginLeft: 6 }}>
                            다름
                          </span>
                        )}
                      </>
                    ) : (
                      <span className="muted">계산 전</span>
                    )}
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>

      <div className="inlineRow" style={{ marginTop: 10, justifyContent: 'flex-end' }}>
        {auto && (
          <label className="checkItem" style={{ marginRight: 'auto' }}>
            <input type="checkbox" checked={applyCalc} onChange={(e) => onApplyCalc(e.target.checked)} />
            저장할 때 계산 결과를 기준금액으로 반영
          </label>
        )}
        <span className="field__label">합계</span>
        <span
          style={{
            fontSize: 18,
            fontWeight: 700,
            color: 'var(--navy-800)',
            fontVariantNumeric: 'tabular-nums',
          }}
        >
          {won(total)}
        </span>
        <span className="hint">원</span>
      </div>

      {auto && !applyCalc && calc?.changed && (
        <Notice tone="warn">
          기간이나 휴업일이 바뀌어 계산 결과가 지금 기준금액과 다릅니다. 위 칸을 켜고 저장하면
          반영됩니다.
        </Notice>
      )}
      {auto && (
        <div className="hint" style={{ marginTop: 8 }}>
          휴업일은 [수강료 일괄 계산]에서, 날짜별 휴강·보강은 [행정자료 › 맞춤형 강사료]에서
          관리합니다. 수강중인 학생의 금액은 여기서 바뀌지 않습니다.
          {customFee.ready &&
            !customFee.on &&
            ' [맞춤형 강사료] 화면은 지금 숨겨 두었습니다 — [시스템 설정 › 일반 설정]에서 다시 켤 수 있습니다.'}
        </div>
      )}
    </>
  )
}
