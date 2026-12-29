import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { Visit } from '../dash/maker'
import { AppError, type Boot, type Firewall, type Settings, type Snapshot } from './types'

export interface Bridge {
  boot(): Promise<Boot>
  /** The first picture is ready, the window may appear. */
  painted(): void
  onState(cb: (s: Snapshot) => void): void
  /** Files are being dragged over the window. */
  onDrag(cb: (over: boolean) => void): void
  onFocus(cb: (focused: boolean) => void): void
  /** Each says how many files were taken. */
  pickFiles(): Promise<number>
  paste(): Promise<number>
  open(id: number): Promise<void>
  reveal(id: number): Promise<void>
  dismiss(id: number): Promise<void>
  clear(): Promise<void>
  openInbox(): Promise<void>
  pickFolder(current: string): Promise<string | null>
  save(settings: Settings): Promise<Settings>
  newCode(): Promise<void>
  useAddress(ip: string): Promise<void>
  firewall(): Promise<Firewall>
  /** Asks Windows for the administrator's permission. */
  allow(): Promise<Firewall>
  openLicenses(): Promise<void>
  /** Goes to the place of the maker. */
  visit(what: Visit): Promise<void>
  /** Leaves for good, whatever closing the window means. */
  quit(): void
  minimize(): void
  close(): void
  drag(): void
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args)
  } catch (e) {
    const err = e as { code?: string; message?: string }
    throw new AppError(err?.code ?? 'internal', err?.message ?? String(e))
  }
}

function tauri(): Bridge {
  const win = getCurrentWindow()
  return {
    boot: () => call('boot'),
    painted: () => void call('painted'),
    onState: (cb) => void listen<Snapshot>('state', (e) => cb(e.payload)),
    onDrag: (cb) => void listen<boolean>('drag', (e) => cb(e.payload)),
    onFocus: (cb) => void win.onFocusChanged((e) => cb(e.payload)),
    pickFiles: () => call('pick_files'),
    paste: () => call('paste'),
    open: (id) => call('open_item', { id }),
    reveal: (id) => call('reveal_item', { id }),
    dismiss: (id) => call('dismiss', { id }),
    clear: () => call('clear'),
    openInbox: () => call('open_inbox'),
    pickFolder: (current) => call('pick_folder', { current }),
    save: (settings) => call('save_settings', { settings }),
    newCode: () => call('new_code'),
    useAddress: (ip) => call('use_address', { ip }),
    firewall: () => call('firewall'),
    allow: () => call('allow_phones'),
    openLicenses: () => call('open_licenses'),
    visit: (what) => call('visit', { what }),
    quit: () => void call('quit'),
    minimize: () => void win.minimize(),
    close: () => void win.close(),
    drag: () => void win.startDragging(),
  }
}

export const bridge: Bridge = __DEMO__ ? (await import('./mock')).mock() : tauri()
