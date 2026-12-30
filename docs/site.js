(() => {
  const root = document.documentElement
  const all = (s, r = document) => [...r.querySelectorAll(s)]
  const one = (s, r = document) => r.querySelector(s)

  // the language that was chosen is kept for all the sites of Gamer Centre
  for (const a of all('.lang a')) a.addEventListener('click', () => { try { localStorage.setItem('gc-lang', a.hreflang) } catch {} })

  // on a phone an installer for Windows is of no use: the link goes to the computer instead
  const ua = navigator.userAgent
  const phone = /Android|iPhone|iPad|iPod/.test(ua) || (/Mac/.test(ua) && navigator.maxTouchPoints > 1)
  if (phone) {
    root.classList.add('phone')
    for (const b of all('.get .pc')) one('span', b).textContent = b.dataset.phone
    for (const b of all('.share')) b.addEventListener('click', async () => {
      const link = location.href.split('#')[0]
      try {
        if (navigator.share) return await navigator.share({ title: document.title, url: link })
        await navigator.clipboard.writeText(link)
        one('span', b).textContent = b.dataset.done
      } catch {}
    })
  }

  // the stage: a switch below, the program above
  const stage = one('.stage'), app = document.body.dataset.app
  const seg = one('.seg'), buttons = all('.seg button'), stills = all('.view img[data-state], .tel img[data-state]'), cap = one('.cap span')
  let state = 0, act = null
  function show(n, by) {
    state = n
    buttons.forEach((b, i) => { b.setAttribute('aria-checked', i === n); b.tabIndex = i === n ? 0 : -1 })
    stills.forEach(i => {
      const on = +i.dataset.state === n
      if (on && i.dataset.src) { i.src = i.dataset.src; delete i.dataset.src }
      i.classList.toggle('on', on)
    })
    if (cap) cap.textContent = buttons[n].dataset.cap
    if (act && by) act(n)
  }
  buttons.forEach((b, i) => b.addEventListener('click', () => show(i, true)))
  seg?.addEventListener('keydown', e => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key]
    if (!by) return
    e.preventDefault()
    const n = (state + by + buttons.length) % buttons.length
    buttons[n].focus({ preventScroll: true })
    show(n, true)
  })
  if (buttons.length) show(0)

  const nap = ms => new Promise(r => setTimeout(r, ms))
  /** The program itself, in a frame. Pictures stay where there is no room for it. */
  window.gcLive = async (src, { drive, ready, wide = 900 }) => {
    if (phone || innerWidth < wide) return
    const view = one('.view'), frame = document.createElement('iframe')
    frame.title = view.dataset.title
    frame.src = src
    view.append(frame)
    await new Promise(r => frame.addEventListener('load', r, { once: true }))
    const w = frame.contentWindow
    // in the program the wheel stops at the edge of a list; here it goes on and turns the page
    const free = w.document.createElement('style')
    free.textContent = '*{overscroll-behavior:auto!important}'
    w.document.head.append(free)
    // what the program brings into view, it brings inside its own window: the page around stays where it is
    const inside = el => {
      for (let n = el.parentElement; n; n = n.parentElement) {
        const y = w.getComputedStyle(n).overflowY
        if ((y !== 'auto' && y !== 'scroll') || n.scrollHeight <= n.clientHeight + 1) continue
        const a = el.getBoundingClientRect(), b = n.getBoundingClientRect()
        n.scrollTop += a.top < b.top ? a.top - b.top : a.bottom > b.bottom ? a.bottom - b.bottom : 0
        return
      }
    }
    const html = w.HTMLElement.prototype, focus = html.focus
    html.focus = function (o) { focus.call(this, { ...o, preventScroll: true }); if (!o?.preventScroll) inside(this) }
    w.Element.prototype.scrollIntoView = function () { inside(this) }
    for (let i = 0; i < 200 && !ready(w); i++) await nap(50)
    if (!ready(w)) return void frame.remove()
    let turn = 0
    act = async n => {
      const mine = ++turn, held = document.activeElement
      await drive(w, n, () => mine === turn)
      if (document.activeElement === frame && held && held !== frame) held.focus({ preventScroll: true })
    }
    if (state) await act(state)
    stage.classList.add('live')
    return w
  }
  window.gcTools = {
    nap, one, all, phone,
    key: (w, o) => (w.document.activeElement ?? w.document.body).dispatchEvent(new w.KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...o })),
  }
})()

/* DROPPER: the window and, beside it, the page on the phone. Files that do not exist travel between them. */
{
  const { nap, one } = gcTools
  const MB = 1048576
  const [slides, film] = { en: ['Slides.pptx', 'Holiday.mp4'], uk: ['Презентація.pptx', 'Відпустка.mp4'], ru: ['Презентация.pptx', 'Отпуск.mp4'] }[GC.lang]
  // the code in the window leads somewhere: to this very page
  const here = one('link[rel=canonical]').href
  let id = 100
  const item = (way, name, kind, mb, batch) => ({ id: ++id, way, name, kind, size: mb * MB, folder: false, stage: 'waiting', moved: 0, error: null, batch })
  const copy = list => list.map(i => ({ ...i }))
  let tel = null

  /** The phone: the same page that DROPPER serves, 390 points wide. */
  async function phone() {
    const box = one('.tel div'), frame = document.createElement('iframe')
    frame.title = 'DROPPER, iPhone/Android'
    frame.src = `${GC.base}demo/telefon.html?lang=${GC.lang}`
    box.append(frame)
    const fit = () => { const k = box.clientWidth / 389; frame.style.cssText = `width:390px;height:${(box.clientHeight * 0.95) / k}px;transform:scale(${k})` }
    fit()
    new ResizeObserver(fit).observe(box)
    await new Promise(r => frame.addEventListener('load', r, { once: true }))
    for (let i = 0; i < 80 && !frame.contentWindow.play?.link; i++) await nap(50)
    const p = frame.contentWindow.play
    if (!p) return
    p.onpick = () => one('.seg button:nth-child(2)').click()
    p.onsave = () => one('.seg button:nth-child(3)').click()
    tel = p
  }

  gcLive(`${GC.base}demo/?lang=${GC.lang}`, {
    ready: w => w.play && w.document.querySelector('svg'),
    async drive(w, n, still) {
      const { set, scenes } = w.play, calm = { ...scenes.code(), url: here }
      const quiet = () => { if (tel) { tel.outbox.jobs = []; tel.outbox.speed = 0; tel.link.files = [] } }
      quiet()
      if (n === 0) return set({ ...calm, items: [], phones: [] })
      const inward = n === 1, batch = { id: ++id, count: 3, size: 0 }
      const list = inward
        ? [item('in', 'IMG_0420.jpeg', 'image', 3.1, batch), item('in', 'IMG_0421.jpeg', 'image', 3.4, batch), item('in', 'IMG_0422.MOV', 'video', 96, batch)]
        : [item('out', slides, 'book', 14, { id: 0, count: 1, size: 14 * MB }), item('out', film, 'video', 88, { id: 0, count: 1, size: 88 * MB })]
      batch.size = list.reduce((a, i) => a + i.size, 0)
      const whole = batch.size
      const tell = () => {
        const seen = inward ? list.filter(x => x.stage !== 'waiting').reverse() : list
        set({ phones: ['iPhone'], items: copy(seen) })
        if (!tel) return
        if (inward) {
          tel.outbox.jobs = list.map(i => ({ key: 'k' + i.id, name: i.name, size: i.size, sent: i.moved, stage: i.stage, error: '' }))
          tel.outbox.speed = 26 * MB
        } else tel.link.files = copy(list)
      }
      set({ ...calm, phones: ['iPhone'], items: inward ? [] : copy(list) })
      if (!inward) tell()
      await nap(700)
      // it goes on by itself; the caller does not wait
      ;(async () => {
        for (const i of list) {
          i.stage = 'moving'
          const steps = Math.max(5, Math.round(i.size / MB / 2.6))
          for (let k = 1; k <= steps; k++) {
            if (!still()) return
            i.moved = (i.size * k) / steps
            tell()
            if (GC.stop && list.reduce((a, x) => a + x.moved, 0) >= whole * GC.stop) return
            await nap(95)
          }
          i.stage = 'done'
        }
        if (still()) tell()
      })()
    },
  }).then(async w => {
    if (!w) return
    w.play.set({ url: here })
    await phone()
    if (tel) one('.tel').classList.add('live')
  })
}
