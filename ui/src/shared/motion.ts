import { calm } from '../dash/motion'

export { calm }

type Options = { duration?: number }

export const fade = (_: Element, { duration = 180 }: Options = {}) => ({
  duration: calm() ? 0 : duration,
  css: (k: number) => `opacity: ${k}`,
})

/** Makes room as it appears, so the rest of a list glides instead of jumping. */
export const unfold = (node: HTMLElement, { duration = 320 }: Options = {}) => {
  const height = node.offsetHeight
  return {
    duration: calm() ? 0 : duration,
    easing: (k: number) => 1 - (1 - k) ** 4,
    css: (k: number) => `height: ${k * height}px; opacity: ${k}; overflow: hidden`,
  }
}
