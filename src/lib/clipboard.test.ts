import { afterEach, expect, test, vi } from 'vitest'

import { copyText } from './clipboard'

afterEach(() => vi.unstubAllGlobals())

/** 옛 방식(execCommand)이 `ok` 를 돌려주는 가짜 화면 */
function fakeDocument(ok: boolean) {
  const box = { value: '', style: {}, setAttribute() {}, select() {}, remove: vi.fn() }
  const doc = {
    activeElement: null,
    body: { appendChild() {} },
    createElement: () => box,
    execCommand: vi.fn(() => ok),
  }
  vi.stubGlobal('document', doc)
  return { box, doc }
}

test('클립보드에 그대로 넣는다', async () => {
  const writeText = vi.fn(async () => {})
  vi.stubGlobal('navigator', { clipboard: { writeText } })
  await copyText('010-0000-0001')
  expect(writeText).toHaveBeenCalledWith('010-0000-0001')
})

test('막히면 옛 방식으로 하고, 그래도 안 되면 알린다', async () => {
  vi.stubGlobal('navigator', { clipboard: { writeText: () => Promise.reject(new Error('막힘')) } })
  const good = fakeDocument(true)
  await copyText('010-0000-0001')
  expect(good.box.value).toBe('010-0000-0001')
  expect(good.box.remove).toHaveBeenCalled()

  const bad = fakeDocument(false)
  await expect(copyText('010-0000-0001')).rejects.toThrow()
  expect(bad.box.remove).toHaveBeenCalled()
})
