export interface Item {
  id: number
  way: 'in' | 'out'
  name: string
  size: number
  kind: string
  folder: boolean
  stage: 'waiting' | 'moving' | 'done' | 'failed'
  moved: number
  error: string | null
  /** What the phone sends in one go; the id is 0 for files from the computer. */
  batch: { id: number; count: number; size: number }
}
