// The window without the computer behind it: ?scene=… picks what to show.
import type { Item } from '../shared/types'
import type { Bridge } from './bridge'
import type { Boot, Settings, Snapshot } from './types'

const params = new URLSearchParams(location.search)
const scene = params.get('scene') ?? 'code'
const MB = 1024 * 1024
/** Names are Ukrainian only in a Ukrainian window. */
const say = (uk: string, en: string) => (params.get('lang') === 'uk' ? uk : en)

let id = 40
const item = (way: Item['way'], name: string, kind: string, mb: number, stage: Item['stage'], part = 1, more: Partial<Item> = {}): Item => ({
  id: --id, way, name, kind, size: mb * MB, folder: kind === 'folder', stage,
  moved: stage === 'waiting' && way === 'out' ? 0 : mb * MB * part, error: null, batch: { id: way === 'in' ? id : 0, count: 1, size: mb * MB }, ...more,
})

const url = 'http://192.168.0.104:48100/d/k7mw2p9xqh4v8znb3tcy6rjd5s/'
const base: Snapshot = {
  items: [], phones: [], url, ip: '192.168.0.104',
  addresses: [{ ip: '192.168.0.104', name: 'Wi-Fi' }],
}
const many = () => [
  item('out', say('Договір оренди квартири.pdf', 'Rental agreement.pdf'), 'book', 2.2, 'waiting'),
  item('in', 'IMG_0418.jpeg', 'image', 3.4, 'done'),
  item('in', 'IMG_0417.MOV', 'video', 284, 'done'),
  item('out', say('Карпати 2026', 'Carpathians 2026'), 'folder', 512, 'done', 1, { folder: true }),
  item('in', say('Нотатки з наради та дуже довга назва файлу, що не вміщується.pages', 'Notes from the meeting with a very long name that does not fit.pages'), 'book', 0.4, 'done'),
  item('in', say('сканування.pdf', 'scan.pdf'), 'book', 1.1, 'failed', 0.4, { error: 'disk_full' }),
]
const scenes: Record<string, () => Snapshot> = {
  code: () => base,
  offline: () => ({ ...base, url: null, ip: null, addresses: [] }),
  linked: () => ({ ...base, phones: ['iPhone'] }),
  list: () => ({ ...base, phones: ['iPhone'], items: many() }),
  codelist: () => ({ ...base, items: many() }),
  receiving: () => ({
    ...base, phones: ['iPhone'],
    items: [
      item('in', 'IMG_0420.jpeg', 'image', 3.1, 'moving', 0.35, { batch: { id: 7, count: 12, size: 60 * MB } }),
      item('in', 'IMG_0419.jpeg', 'image', 3.4, 'moving', 0.8, { batch: { id: 7, count: 12, size: 60 * MB } }),
      item('in', 'IMG_0418.jpeg', 'image', 3.4, 'done', 1, { batch: { id: 7, count: 12, size: 60 * MB } }),
      ...many().slice(2),
    ],
  }),
  sending: () => ({ ...base, phones: ['iPhone'], items: [item('out', say('Відпустка.mp4', 'Holiday.mp4'), 'video', 800, 'moving', 0.62)] }),
  networks: () => ({
    ...base,
    addresses: [{ ip: '192.168.0.104', name: 'Wi-Fi' }, { ip: '192.168.1.12', name: 'Ethernet' }, { ip: '10.8.0.2', name: 'WireGuard Tunnel' }],
  }),
}

export function mock(): Bridge {
  let state = (scenes[scene] ?? scenes.code)()
  let settings: Settings = {
    language: (params.get('lang') as Settings['language']) ?? 'en',
    folder: say('C:\\Users\\Олена\\Downloads', 'C:\\Users\\Olena\\Downloads'),
    autostart: false, background: true, notify: true,
  }
  let tell: (s: Snapshot) => void = () => {}
  let drag: (over: boolean) => void = () => {}
  const set = (change: Partial<Snapshot>) => tell((state = { ...state, ...change }))
  // for playing scenes from the outside
  Object.assign(window, { play: { set, drag: (over: boolean) => drag(over), scenes, get state() { return state } } })
  const no = async () => {}
  return {
    boot: async (): Promise<Boot> => ({ version: __VERSION__, settings, state }),
    painted: () => {},
    onState: (cb) => (tell = (s) => cb(structuredClone(s))),
    onDrag: (cb) => (drag = cb),
    onFocus: () => {},
    pickFiles: async () => (set({ items: [item('out', say('Презентація.pptx', 'Slides.pptx'), 'book', 14, 'waiting'), ...state.items] }), 1),
    paste: async () => 0,
    open: no,
    reveal: no,
    dismiss: async (x) => set({ items: state.items.filter((i) => i.id !== x) }),
    clear: async () => set({ items: state.items.filter((i) => i.stage === 'waiting' || i.stage === 'moving') }),
    openInbox: no,
    pickFolder: async () => say('D:\\Фото з телефона', 'D:\\Photos from the phone'),
    save: async (s) => (settings = s),
    newCode: no,
    useAddress: async (ip) => set({ ip, url: url.replace('192.168.0.104', ip) }),
    firewall: async () => (params.get('wall') as 'open') ?? 'open',
    allow: async () => 'open',
    openLicenses: no,
    visit: no,
    quit: () => {},
    minimize: () => {},
    close: () => {},
    drag: () => {},
  }
}
