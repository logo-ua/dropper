import { bridge } from './bridge'

/** Lets an empty stretch of the interface move the window, like a title bar. */
export function grab(e: MouseEvent) {
  if (e.button !== 0 || e.detail !== 1 || (e.target as HTMLElement).closest('button, input, .seg')) return
  e.preventDefault()
  bridge.drag()
}
