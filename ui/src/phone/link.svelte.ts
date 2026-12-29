// The line to the computer: news come in here, and a lost line is picked up again.
import { locale, speak, type Language } from '../dash/speech.svelte'
import type { Item } from '../shared/types'

interface State {
  computer: string
  language: Language
  host: string
  port: number
  aside: number
  files: Item[]
}

export const link = $state({
  computer: '',
  host: '',
  port: 0,
  aside: 0,
  files: [] as Item[],
  online: true,
  expired: false,
})

/** Opened from the Home Screen, without the browser around it. */
export const standalone =
  matchMedia('(display-mode: standalone)').matches || (navigator as { standalone?: boolean }).standalone === true

const agent = navigator.userAgent
const device =
  /iPhone/.test(agent) ? 'iPhone'
  : /iPad/.test(agent) || (/Macintosh/.test(agent) && navigator.maxTouchPoints > 1) ? 'iPad'
  : /Android/.test(agent) ? 'Android'
  : 'Phone'
/** There every file simply goes to Downloads; iOS is particular about it. */
export const android = device === 'Android'

const me = [...crypto.getRandomValues(new Uint8Array(8))].map((b) => b.toString(16).padStart(2, '0')).join('')
const who = `phone=${me}&name=${encodeURIComponent(device)}`

function apply(s: State) {
  if (locale.code !== s.language || !document.documentElement.dir) speak(s.language)
  link.computer = s.computer
  link.host = s.host
  link.port = s.port
  link.aside = s.aside
  // the same objects stay, so rows keep their place and only change
  const known = new Map(link.files.map((f) => [f.id, f]))
  link.files = s.files.map((f) => Object.assign(known.get(f.id) ?? f, f))
}

let source: EventSource | null = null
let timer = 0
const returned = new Set<() => void>()

/** Runs at the next sign of life from the computer. */
export function onReturn(f: () => void): () => void {
  returned.add(f)
  return () => returned.delete(f)
}

function alive() {
  link.online = true
  for (const f of [...returned]) f()
  clearTimeout(timer)
  // the computer gives a sign every four seconds
  timer = window.setTimeout(() => void lost(), 11_000)
}

function listen() {
  clearTimeout(timer)
  source?.close()
  source = new EventSource(`news?${who}`)
  source.addEventListener('state', (e) => {
    apply(JSON.parse((e as MessageEvent<string>).data))
    alive()
  })
  source.addEventListener('beat', alive)
  source.addEventListener('expired', expire)
  source.onerror = () => void lost()
  timer = window.setTimeout(() => void lost(), 6000)
}

function expire() {
  link.expired = true
  clearTimeout(timer)
  source?.close()
}

let looking = false
/** Asks until the computer answers, then listens again. */
async function lost() {
  if (looking || link.expired) return
  looking = true
  clearTimeout(timer)
  source?.close()
  for (let misses = 0; !document.hidden; ) {
    const answer = await ask('ping', 4000)
    if (answer === 200) break
    if (answer === 403) {
      looking = false
      return expire()
    }
    if (++misses > 1) link.online = false
    await new Promise((r) => setTimeout(r, 1500))
  }
  looking = false
  if (!document.hidden) listen()
}

/** The status of an answer, 0 when there is none. */
export async function ask(url: string, patience: number): Promise<number> {
  const stop = new AbortController()
  const alarm = setTimeout(() => stop.abort(), patience)
  try {
    return (await fetch(url, { cache: 'no-store', signal: stop.signal })).status
  } catch {
    return 0
  } finally {
    clearTimeout(alarm)
  }
}

export function connect() {
  const first = document.getElementById('state')
  if (first?.textContent) apply(JSON.parse(first.textContent))
  listen()
  // a phone put aside should not look present on the computer
  document.addEventListener('visibilitychange', () => {
    if (link.expired) return
    if (document.hidden) {
      clearTimeout(timer)
      source?.close()
      navigator.sendBeacon(`leave?${who}`)
    } else listen()
  })
  window.addEventListener('pagehide', () => navigator.sendBeacon(`leave?${who}`))
  // back from the browser's memory, with the old connection long gone
  window.addEventListener('pageshow', (e) => e.persisted && !link.expired && listen())
}

// ---------------------------------------------------------------- addresses

/**
 * Where a file is saved from. In a page opened from the Home Screen iOS shows a
 * download without a way back, unless it belongs to another site; the same
 * server at its second port counts as one, and gets a window with "Done".
 */
export function saveFrom(path: string): { href: string; target?: string } {
  if (!standalone || !link.aside) return { href: path }
  const url = new URL(path, location.href)
  url.port = String(link.aside)
  return { href: url.href, target: '_blank' }
}

export const fileUrl = (f: Item) => `out/${f.id}/${encodeURIComponent(f.folder ? `${f.name}.zip` : f.name)}`

/** This page under the computer's name, which survives a change of address. */
export async function lastingAddress(): Promise<string | null> {
  if (!link.host || location.hostname === link.host) return null
  const url = new URL(location.href)
  url.host = `${link.host}:${link.port}`
  return (await ask(new URL('ping', url).href, 2500)) === 200 ? url.href : null
}
