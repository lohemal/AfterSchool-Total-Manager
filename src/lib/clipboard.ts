/** 글을 클립보드에 넣는다. 실패하면 던진다 — 화면이 '복사 못 함'을 알려야 한다. */
export async function copyText(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text)
    return
  } catch {
    // 권한이나 초점 때문에 막힌 경우 — 아래의 옛 방법으로 한 번 더 해 본다
  }
  const area = document.createElement('textarea')
  area.value = text
  area.style.position = 'fixed'
  area.style.opacity = '0'
  document.body.appendChild(area)
  area.select()
  let ok = false
  try {
    ok = document.execCommand('copy')
  } finally {
    area.remove()
  }
  if (!ok) throw new Error('클립보드에 복사하지 못했습니다.')
}
