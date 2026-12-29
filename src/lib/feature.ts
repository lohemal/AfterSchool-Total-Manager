/**
 * 쓸지 말지 고를 수 있는 기능 (v0.1.16).
 *
 * 값은 업무 DB 의 `app_setting` 에 둔다 — Rust 도 이 값을 보고 기록하기 때문이다
 * (숨긴 동안 생긴 수강 변동은 '미안내'로 쌓지 않는다). 백업·복원에 함께 따라간다.
 * `app_setting` 에는 자료판 트리거가 없어 켜고 꺼도 정산은 그대로다.
 *
 * 기능을 더하려면 여기에 한 줄을 더하고 메뉴에 `feature` 를 적는다. 주소로 바로 들어오는 것은
 * `FeatureGate`(App)가 막는다. 숨기는 것은 화면뿐이다 — 자료와 정산에는 손대지 않는다.
 */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'

import { api } from '@/ipc/api'

export const FEATURES = {
  enrollNotice: 'feature.enroll_notice',
  dreamPayment: 'feature.dream_payment',
  customFee: 'feature.custom_fee',
} as const

export type FeatureKey = keyof typeof FEATURES

/**
 * 저장된 적이 없을 때의 값 (v0.1.17). 사람이 켜거나 끈 적이 있으면 그 값이 먼저다.
 * 수강 변동 안내는 Rust(`repo/notice.rs` 의 `DEFAULT_ON`)도 같은 기본값을 쓴다 — 함께 고친다.
 */
export const DEFAULT_ON: Record<FeatureKey, boolean> = {
  enrollNotice: false,
  dreamPayment: false,
  customFee: true,
}

export function isOn(key: FeatureKey, value: string | null | undefined): boolean {
  return value == null ? DEFAULT_ON[key] : value !== '0'
}

export function useFeature(key: FeatureKey) {
  const qc = useQueryClient()
  const name = FEATURES[key]
  const q = useQuery({ queryKey: ['setting', name], queryFn: () => api.getSetting(name) })
  const set = useMutation({
    mutationFn: (on: boolean) => api.setSetting(name, on ? '1' : '0'),
    onSuccess: (_r, on) => qc.setQueryData(['setting', name], on ? '1' : '0'),
  })
  return {
    /** 읽는 동안에는 숨겨 둔다 — 끈 기능이 잠깐 보였다 사라지지 않게 */
    on: q.isSuccess && isOn(key, q.data),
    ready: q.isSuccess,
    /** 아직 읽는 중. 읽지 못한 것은 끝난 것으로 본다 — 화면이 빈 채로 남지 않게 */
    pending: q.isPending,
    set: set.mutateAsync,
    busy: set.isPending,
  }
}
