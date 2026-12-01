import { describe, expect, it } from 'vitest'

import { defaultSplit, splitProblem } from './refundFund'

const base = { refund: 7300, preSelfPay: 20000, preVoucher: 10000, preFreeVoucher: 0 }

describe('환불 재원 나누기', () => {
  it('기본값은 수익자 우선', () => {
    expect(defaultSplit(base)).toEqual({ voucher: 0, freeVoucher: 0 })
    // 수익자가 모자라면 이용권 → 자유수강권
    expect(defaultSplit({ refund: 8000, preSelfPay: 3000, preVoucher: 2000, preFreeVoucher: 9000 })).toEqual({
      voucher: 2000,
      freeVoucher: 3000,
    })
  })
  it('7,300원 사례(이용권 300)는 통과, 초과는 막는다', () => {
    expect(splitProblem(base, 300, 0)).toBeNull()
    expect(splitProblem(base, 12000, 0)).not.toBeNull()
    expect(splitProblem(base, 0, 100)).not.toBeNull()
    expect(splitProblem(base, 5000, 5000)).not.toBeNull()
  })
})
