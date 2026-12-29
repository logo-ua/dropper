import { tick } from 'svelte'
import { settle } from '../dash/host'
import { speak } from '../dash/speech.svelte'
import { Meter } from '../shared/meter'
import type { Item } from '../shared/types'
import { bridge } from './bridge'
import { AppError, type Address, type Firewall, type Settings, type Snapshot } from './types'
import { t, type Key } from './i18n.svelte'
import { grab } from './window'

export const app = $state({
  ready: false,
  version: '',
  settings: {} as Settings,
  items: [] as Item[],
  phones: [] as string[],
  url: null as string | null,
  addresses: [] as Address[],
  ip: null as string | null,
  firewall: 'unknown' as Firewall,
  sheet: null as null | 'settings' | 'help' | 'about',
  /** The code is wanted although a phone is here. */
  code: false,
  dragging: false,
  focused: true,
  toasts: [] as { id: number; text: string }[],
  /** What is moving, or has just finished moving. */
  batch: { ids: [] as number[], moving: false, speed: 0 },
})

// ---------------------------------------------------------------- news

function apply(s: Snapshot) {
  const known = new Map(app.items.map((i) => [i.id, i]))
  app.items = s.items.map((i) => Object.assign(known.get(i.id) ?? i, i))
  if (app.phones.length === 0 && s.phones.length > 0) app.code = false
  app.phones = s.phones
  app.url = s.url
  app.addresses = s.addresses
  app.ip = s.ip
  follow()
}

const meter = new Meter()
let quiet = 0

/** Files that move at the same time, or right after each other, belong together. */
function follow() {
  const moving = app.items.filter((i) => i.stage === 'moving')
  if (moving.length) {
    clearTimeout(quiet)
    quiet = 0
    if (!app.batch.moving) {
      meter.reset()
      app.batch = { ids: [], moving: true, speed: 0 }
    }
  }
  if (!app.batch.moving) return

  // small files of the same batch may be done before anyone sees them move
  const known = new Set(app.batch.ids)
  const numbers = new Set([...moving, ...batchItems()].map((i) => i.batch.id).filter(Boolean))
  const fresh = app.items.filter((i) => !known.has(i.id) && (i.stage === 'moving' || numbers.has(i.batch.id)))
  if (fresh.length) app.batch.ids.push(...fresh.map((i) => i.id))

  // the next file may be a moment away
  if (moving.length || quiet) return
  quiet = window.setTimeout(() => {
    app.batch.moving = false
    app.batch.speed = 0
    quiet = window.setTimeout(() => {
      quiet = 0
      app.batch.ids = []
    }, 9000)
  }, 900)
}

export function batchItems() {
  const ids = new Set(app.batch.ids)
  return app.items.filter((i) => ids.has(i.id))
}

/** Bytes and files, those that are still on the phone included. */
export function batchTotals() {
  const items = batchItems()
  const groups = new Map<number, Item['batch']>()
  for (const { way, batch } of items) {
    if (way === 'out') continue
    const known = groups.get(batch.id) ?? { id: batch.id, count: 0, size: 0 }
    groups.set(batch.id, { ...known, count: Math.max(known.count, batch.count), size: Math.max(known.size, batch.size) })
  }
  const outgoing = items.filter((i) => i.way === 'out')
  const all = [...groups.values(), ...outgoing.map((i) => ({ count: 1, size: i.size }))]
  return {
    moved: items.reduce((n, i) => n + i.moved, 0),
    size: all.reduce((n, g) => n + g.size, 0),
    count: all.reduce((n, g) => n + g.count, 0),
    done: items.filter((i) => i.stage === 'done').length,
    incoming: items.length - outgoing.length,
    outgoing: outgoing.length,
  }
}

setInterval(() => {
  if (!app.batch.moving) return
  meter.mark(batchTotals().moved)
  app.batch.speed = meter.speed
}, 1000)

// ---------------------------------------------------------------- messages

let toastId = 0
export function toast(text: string) {
  const id = ++toastId
  app.toasts = [...app.toasts.slice(-1), { id, text }]
  setTimeout(() => (app.toasts = app.toasts.filter((x) => x.id !== id)), 3200)
}

/** Runs a request and turns a failure into a message. */
export async function attempt<T>(p: Promise<T>): Promise<T | undefined> {
  try {
    return await p
  } catch (e) {
    const code = e instanceof AppError ? e.code : 'internal'
    const known: Record<string, Key> = {
      open_failed: 't_open_failed', not_allowed: 't_not_allowed', folder_failed: 't_folder_failed',
    }
    toast(known[code] ? t(known[code]) : t('internal', { text: e instanceof Error ? e.message : String(e) }))
  }
}

// ---------------------------------------------------------------- actions

export const choose = () => attempt(bridge.pickFiles())

export async function paste() {
  if ((await attempt(bridge.paste())) === 0) toast(t('t_nothing'))
}

export async function save(change: Partial<Settings>) {
  const saved = await attempt(bridge.save({ ...$state.snapshot(app.settings), ...change }))
  if (saved) app.settings = saved
}

export async function allow() {
  const now = await attempt(bridge.allow())
  if (now) app.firewall = now
}

export async function newCode() {
  await attempt(bridge.newCode())
  app.sheet = null
  toast(t('t_new_code'))
}

/** Opening a program from a phone by a slip of the finger would be too easy. */
export function openItem(i: Item) {
  void attempt(i.kind === 'app' ? bridge.reveal(i.id) : bridge.open(i.id))
}

// ---------------------------------------------------------------- start

settle({
  name: 'DROPPER',
  t,
  grab,
  minimize: () => bridge.minimize(),
  close: () => bridge.close(),
  visit: (what) => void attempt(bridge.visit(what)),
  licenses: () => void attempt(bridge.openLicenses()),
})

export async function start() {
  const boot = await bridge.boot()
  app.version = boot.version
  app.settings = boot.settings
  apply(boot.state)
  $effect.root(() => {
    $effect.pre(() => {
      speak(app.settings.language)
    })
  })
  bridge.onState(apply)
  bridge.onDrag((over) => (app.dragging = over))
  bridge.onFocus((f) => (app.focused = f))
  app.ready = true
  // no animation frames here: a hidden window does not get any
  await Promise.all([tick(), document.fonts.ready])
  bridge.painted()
  app.firewall = (await attempt(bridge.firewall())) ?? 'unknown'
}
