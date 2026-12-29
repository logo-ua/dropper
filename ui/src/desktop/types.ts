import type { Language } from '../dash/speech.svelte'
import type { Item } from '../shared/types'

export interface Settings {
  language: Language
  /** Where received files go. */
  folder: string
  autostart: boolean
  background: boolean
  notify: boolean
}

export interface Address {
  ip: string
  /** The adapter, as Windows calls it. */
  name: string
}

export interface Snapshot {
  items: Item[]
  /** Names of the phones that have the page open. */
  phones: string[]
  /** What the QR code says; null without a network. */
  url: string | null
  addresses: Address[]
  /** The address in the code. */
  ip: string | null
}

export interface Boot {
  version: string
  settings: Settings
  state: Snapshot
}

/** "missing": nothing lets phones through; "blocked": something forbids them. */
export type Firewall = 'open' | 'missing' | 'blocked' | 'unknown'

export class AppError extends Error {
  constructor(public code: string, message: string) {
    super(message)
  }
}
