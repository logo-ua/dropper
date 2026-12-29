/** Speed over the last few seconds, from a counter that only grows. */
export class Meter {
  #marks: [time: number, total: number][] = []

  mark(total: number, now = performance.now()): void {
    const last = this.#marks.at(-1)
    if (last && total < last[1]) this.#marks = []
    this.#marks.push([now, total])
    while (this.#marks.length > 2 && now - this.#marks[0][0] > 4000) this.#marks.shift()
  }

  /** Bytes per second; 0 until there is enough to judge by. */
  get speed(): number {
    const [first, last] = [this.#marks[0], this.#marks.at(-1)]
    if (!first || !last || last[0] - first[0] < 700) return 0
    return ((last[1] - first[1]) / (last[0] - first[0])) * 1000
  }

  reset(): void {
    this.#marks = []
  }
}
