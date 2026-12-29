import { measured, num, perSecond } from '../dash/speech.svelte'

export { bytes, duration, percent } from '../dash/speech.svelte'

export function speed(n: number): string {
  const mb = n / 1024 / 1024
  if (mb < 1) return measured(num(n / 1024), perSecond(1))
  // fixed digits so the number does not jump about
  return measured(num(mb, mb < 10 ? 1 : 0, true), perSecond(2))
}
