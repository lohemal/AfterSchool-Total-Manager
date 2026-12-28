/** 글을 클립보드에 넣는다. 끝내 넣지 못하면 throw — 부른 쪽이 사람에게 알린다. */
export async function copyText(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text)
    return
  } catch {
    // 권한이 막힌 웹뷰에서는 아래 옛 방식으로 한 번 더 해 본다
  }
  const box = document.createElement('textarea')
  box.value = text
  box.setAttribute('readonly', '')
  box.style.position = 'fixed'
  box.style.opacity = '0'
  const before = document.activeElement as HTMLElement | null
  document.body.appendChild(box)
  let ok = false
  try {
    box.select()
    ok = document.execCommand('copy')
  } finally {
    box.remove()
    before?.focus?.()
  }
  if (!ok) throw new Error('클립보드에 복사하지 못했습니다.')
}
