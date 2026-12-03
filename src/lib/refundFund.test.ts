import { describe, expect, it } from 'vitest'

import { defaultSplits, itemProblem, totalProblems } from './refundFund'

describe('환불 재원 나누기 (상한은 학생 전체)', () => {
  it('기본값은 학생 전체 수익자 우선', () => {
    expect(defaultSplits([7000, 300], { selfPay: 20000, voucher: 10000, freeVoucher: 0 })).toEqual([
      { voucher: 0, freeVoucher: 0 },
      { voucher: 0, freeVoucher: 0 },
    ])
    // 수익자가 모자라면 이용권 → 자유수강권
    expect(defaultSplits([8000], { selfPay: 3000, voucher: 2000, freeVoucher: 9000 })).toEqual([
      { voucher: 2000, freeVoucher: 3000 },
    ])
  })

  it('실사용 사례 — 강사료 7,000 수익자 · 수용비 300 이용권은 통과 (항목 기존 배분과 무관)', () => {
    expect(itemProblem(7000, { voucher: 0, freeVoucher: 0 })).toBeNull()
    expect(itemProblem(300, { voucher: 300, freeVoucher: 0 })).toBeNull()
    expect(totalProblems({ selfPay: 20000, voucher: 29500, freeVoucher: 0 }, { selfPay: 7000, voucher: 300, freeVoucher: 0 })).toEqual([])
  })

  it('학생 전체 상한을 넘으면 막는다', () => {
    expect(totalProblems({ selfPay: 5000, voucher: 10000, freeVoucher: 0 }, { selfPay: 7000, voucher: 0, freeVoucher: 0 })[0]).toContain(
      '수익자 부담금은 환불 전 전체 사용액 5,000원까지',
    )
    expect(totalProblems({ selfPay: 5000, voucher: 10000, freeVoucher: 0 }, { selfPay: 999, voucher: 10001, freeVoucher: 0 })).toHaveLength(1)
    expect(itemProblem(300, { voucher: 200, freeVoucher: 200 })).not.toBeNull()
    expect(itemProblem(300, { voucher: -1, freeVoucher: 0 })).not.toBeNull()
  })
})
