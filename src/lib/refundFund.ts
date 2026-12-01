/**
 * 환불 재원 나누기 (v0.1.13) — [재원] 창과 [환불·조정] 창이 함께 쓴다.
 *
 * 수익자 몫은 언제나 `환불액 − 이용권 − 자유수강권` 이라 재원 합계는 총 환불액과 같다.
 * 서버(`refund_fund::save`)가 같은 규칙으로 다시 검사한다.
 */

import { won } from './format'

/** 한 항목의 환불액과 환불 전 재원별 금액 */
export interface SplitBase {
  refund: number
  preSelfPay: number
  preVoucher: number
  preFreeVoucher: number
}

/** 기본값 — 수익자 우선, 모자라면 이용권 → 자유수강권 */
export function defaultSplit(it: SplitBase): { voucher: number; freeVoucher: number } {
  let left = it.refund - Math.min(it.refund, it.preSelfPay)
  const voucher = Math.min(left, it.preVoucher)
  left -= voucher
  const freeVoucher = Math.min(left, it.preFreeVoucher)
  return { voucher, freeVoucher }
}

/** 틀린 점이 있으면 그 문장, 없으면 null */
export function splitProblem(it: SplitBase, voucher: number, freeVoucher: number): string | null {
  const self = it.refund - voucher - freeVoucher
  if (voucher < 0 || freeVoucher < 0) return '음수는 넣을 수 없습니다.'
  if (self < 0) return `지원금 환불액이 총 환불액 ${won(it.refund)}원을 넘습니다.`
  if (voucher > it.preVoucher) return `이용권 사용액 ${won(it.preVoucher)}원보다 많습니다.`
  if (freeVoucher > it.preFreeVoucher) return `자유수강권 사용액 ${won(it.preFreeVoucher)}원보다 많습니다.`
  if (self > it.preSelfPay) return `수익자 부담금 ${won(it.preSelfPay)}원보다 많이 환불합니다.`
  return null
}
