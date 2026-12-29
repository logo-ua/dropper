// Files on their way to the computer. Each goes in pieces; after a broken
// connection the computer says how much it has, and the rest follows.
import { Meter } from '../shared/meter'
import { link, onReturn } from './link.svelte'

const PIECE = 32 * 1024 * 1024
const AT_ONCE = 3
/** Without any progress for this long the connection counts as dead. */
const PATIENCE = 15_000

export interface Job {
  key: string
  name: string
  size: number
  sent: number
  stage: 'waiting' | 'moving' | 'done' | 'failed'
  error: string
}

export const outbox = $state({
  jobs: [] as Job[],
  speed: 0,
})

const files = new Map<string, File>()
const requests = new Map<string, { xhr: XMLHttpRequest; heard: number }>()
const meter = new Meter()

export const busy = () => outbox.jobs.some((j) => j.stage === 'waiting' || j.stage === 'moving')

const key = () => [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join('')

let batch = 0
export function send(list: FileList | null) {
  if (!list?.length) return
  if (!busy()) {
    clear()
    meter.reset()
    batch = 1 + crypto.getRandomValues(new Uint32Array(1))[0] % 0xffff_fff0
  }
  for (const file of list) {
    const job: Job = { key: key(), name: file.name, size: file.size, sent: 0, stage: 'waiting', error: '' }
    files.set(job.key, file)
    outbox.jobs.push(job)
  }
  work()
}

export function clear() {
  outbox.jobs = []
  outbox.speed = 0
  files.clear()
}

export function cancel() {
  const left = outbox.jobs.filter((j) => j.stage === 'waiting' || j.stage === 'moving')
  outbox.jobs = outbox.jobs.filter((j) => !left.includes(j))
  for (const job of left) {
    files.delete(job.key)
    requests.get(job.key)?.xhr.abort()
    if (job.stage === 'moving') void fetch(`in/${job.key}`, { method: 'DELETE' }).catch(() => {})
  }
}

export function retry(job: Job) {
  job.key = renew(job.key)
  job.sent = 0
  job.error = ''
  job.stage = 'waiting'
  work()
}

function renew(old: string): string {
  const fresh = key()
  files.set(fresh, files.get(old)!)
  files.delete(old)
  return fresh
}

let working = 0
function work() {
  while (working < AT_ONCE) {
    const job = outbox.jobs.find((j) => j.stage === 'waiting')
    if (!job) return
    job.stage = 'moving'
    working++
    void deliver(job).finally(() => {
      working--
      work()
    })
  }
}

// ---------------------------------------------------------------- one file

class Refused extends Error {}
interface Standing {
  received: number
  done: boolean
  error?: string
}

async function deliver(job: Job) {
  let vain = 0
  while (files.has(job.key)) {
    if (link.expired) return fail(job, 'other')
    const before = job.sent
    try {
      const now = await put(job)
      job.sent = now.received
      if (now.done) {
        job.stage = 'done'
        files.delete(job.key)
        return
      }
      vain = now.received > before ? 0 : vain + 1
    } catch (e) {
      if (!files.has(job.key)) return // cancelled
      if (e instanceof Refused) return fail(job, e.message)
      await reachable()
      const now = await standing(job)
      if (now?.error) return fail(job, now.error)
      if (now) {
        vain = now.received > before ? 0 : vain + 1
        job.sent = now.received
        if (now.done) continue // one more request, and it answers "done"
      }
    }
    // the line is fine and still nothing gets through: the file is the trouble
    if (vain > 4) return fail(job, 'unreadable')
    if (vain) await new Promise((r) => setTimeout(r, 400 * vain))
  }
}

function fail(job: Job, error: string) {
  job.stage = 'failed'
  job.error = error
}

function put(job: Job): Promise<Standing> {
  const file = files.get(job.key)!
  const at = job.sent
  const about = new URLSearchParams({
    name: job.name,
    size: String(job.size),
    modified: String(Math.max(0, Math.floor(file.lastModified || 0))),
    at: String(at),
    batch: String(batch),
    count: String(outbox.jobs.length),
    total: String(outbox.jobs.reduce((sum, j) => sum + j.size, 0)),
  })
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest()
    const request = { xhr, heard: Date.now() }
    requests.set(job.key, request)
    xhr.open('PUT', `in/${job.key}?${about}`)
    xhr.upload.onprogress = (e) => {
      request.heard = Date.now()
      job.sent = Math.min(job.size, at + e.loaded)
    }
    xhr.onloadend = () => {
      if (requests.get(job.key) === request) requests.delete(job.key)
      if (xhr.status === 404) return resolve({ received: 0, done: false })
      const json = xhr.getResponseHeader('content-type')?.includes('json')
      const reply = json ? JSON.parse(xhr.responseText) : {}
      if (reply.error) reject(new Refused(reply.error))
      else if ('received' in reply) resolve(reply)
      else reject(new Error(`no answer, ${xhr.status}`))
    }
    xhr.send(file.slice(at, at + PIECE))
  })
}

/** How much the computer has; null when it does not answer. */
async function standing(job: Job): Promise<Standing | null> {
  const stop = new AbortController()
  const alarm = setTimeout(() => stop.abort(), 6000)
  try {
    const r = await fetch(`in/${job.key}`, { cache: 'no-store', signal: stop.signal })
    return r.status === 404 ? { received: 0, done: false } : await r.json()
  } catch {
    return null
  } finally {
    clearTimeout(alarm)
  }
}

const reachable = () =>
  new Promise<void>((resolve) => {
    if (link.online && !document.hidden) return setTimeout(resolve, 300)
    const stop = onReturn(() => {
      stop()
      resolve()
    })
  })

// ---------------------------------------------------------------- once a second

setInterval(() => {
  const now = Date.now()
  for (const request of [...requests.values()]) if (now - request.heard > PATIENCE) request.xhr.abort()
  if (!busy()) return
  meter.mark(outbox.jobs.reduce((sum, j) => sum + j.sent, 0))
  outbox.speed = meter.speed
}, 1000)

// a connection from before the phone fell asleep has three seconds to show it is alive
document.addEventListener('visibilitychange', () => {
  if (document.hidden) return
  for (const request of requests.values()) request.heard = Math.min(request.heard, Date.now() - PATIENCE + 3000)
})
