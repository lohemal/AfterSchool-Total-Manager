/**
 * 환불 재원 나누기 — [재원] 창과 [환불·조정] 창이 함께 쓴다.
 *
 * 수익자 몫은 언제나 `환불액 − 이용권 − 자유수강권` 이라 재원 합계는 총 환불액과 같다.
 *
 * ## 상한은 학생 전체 재원이다 (v0.1.14)
 *
 * 방과후드림은 학생 전체 환불액을 재원별로 나눈다. 그래서 항목마다 검사하는 것은
 * 음수 · 합계뿐이고, 재원별 상한은 **학생 전체 환불 전 재원 사용액**으로 본다.
 * 항목의 기존 배분(강사료 수익자 0원 등)은 참고일 뿐 상한이 아니다.
 * 서버(`settle_with_refunds`)가 같은 규칙으로 다시 검사한다.
 */

import { won } from './format'

/** 재원별 금액 (수익자 · 이용권 · 자유수강권) */
export interface Funds {
  selfPay: number
  voucher: number
  freeVoucher: number
}

/** 항목 하나의 지원금 몫 */
export interface Split {
  voucher: number
  freeVoucher: number
}

/** 항목 하나의 틀린 점 — 음수 · 지원금 몫이 항목 환불액보다 많음. 없으면 null */
export function itemProblem(refund: number, s: Split): string | null {
  if (s.voucher < 0 || s.freeVoucher < 0) return '음수는 넣을 수 없습니다.'
  if (s.voucher + s.freeVoucher > refund) return `지원금 환불액이 이 항목 환불액 ${won(refund)}원을 넘습니다.`
  return null
}

/** 학생 전체 재원별 상한을 넘는 것들. 없으면 빈 목록 */
export function totalProblems(cap: Funds, sum: Funds): string[] {
  const out: string[] = []
  const check = (want: number, had: number, what: string) => {
    if (want > had) out.push(`${what}은 환불 전 전체 사용액 ${won(had)}원까지 환불할 수 있습니다 (지정 ${won(want)}원).`)
  }
  check(sum.selfPay, cap.selfPay, '수익자 부담금')
  check(sum.voucher, cap.voucher, '방과후 이용권')
  check(sum.freeVoucher, cap.freeVoucher, '자유수강권')
  return out
}

/**
 * 기본값 — 학생 전체 기준 수익자 우선. 수익자 부담이 모자라면 이용권 → 자유수강권.
 * 항목 차례대로 채운다.
 */
export function defaultSplits(refunds: number[], cap: Funds): Split[] {
  let self = cap.selfPay
  let voucher = cap.voucher
  let free = cap.freeVoucher
  return refunds.map((r) => {
    let left = r
    const s = Math.min(left, Math.max(0, self))
    left -= s
    self -= s
    const v = Math.min(left, Math.max(0, voucher))
    left -= v
    voucher -= v
    const f = Math.min(left, Math.max(0, free))
    free -= f
    return { voucher: v, freeVoucher: f }
  })
}
