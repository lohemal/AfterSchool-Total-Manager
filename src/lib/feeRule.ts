/** 수강료 자동 계산 화면이 함께 쓰는 것 (v0.1.15). 셈은 서버(`repo::fee_rule`)가 한다. */

import type { DeptCalc, FeeUnit } from '@/ipc/types'

import { won } from './format'

export const UNIT_LABEL: Record<FeeUnit, string> = {
  PER_SESSION: '1차시당',
  PER_TWO_SESSIONS: '2차시당',
  PER_CLASS: '수업 1회당',
}

/** 계산이 끝나 반영할 수 있는 부서인가 */
export function applicable(r: DeptCalc): boolean {
  return r.hasRule && r.problem === null
}

/** `+8,000` · `-7,000` · `0` */
export function signed(n: number): string {
  return n > 0 ? `+${won(n)}` : won(n)
}
