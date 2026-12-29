<script lang="ts">
  import Mark from '../dash/Mark.svelte'
  import { bytes, duration, percent, speed } from '../shared/format'
  import { glyph } from '../shared/icons'
  import { fade, unfold } from '../shared/motion'
  import Resizing from '../shared/Resizing.svelte'
  import type { Item } from '../shared/types'
  import Plate from '../shared/Plate.svelte'
  import Gallery from './Gallery.svelte'
  import HomeSheet from './HomeSheet.svelte'
  import { files as countFiles, t, type Key } from './i18n.svelte'
  import { android, fileUrl, lastingAddress, link, saveFrom, standalone } from './link.svelte'
  import { busy, cancel, clear, outbox, retry, send, type Job } from './outbox.svelte'

  // ---------------------------------------------------------------- sending

  const total = $derived(outbox.jobs.reduce((sum, j) => sum + j.size, 0))
  const sent = $derived(outbox.jobs.reduce((sum, j) => sum + (j.stage === 'done' ? j.size : j.sent), 0))
  const done = $derived(outbox.jobs.filter((j) => j.stage === 'done').length)
  const failed = $derived(outbox.jobs.filter((j) => j.stage === 'failed'))
  const sending = $derived(busy())
  const left = $derived(outbox.speed > 0 ? (total - sent) / outbox.speed : 0)

  const mode = $derived(
    link.expired ? 'expired'
    : !link.online ? 'lost'
    : sending ? 'sending'
    : done > 0 ? 'done'
    : 'ready',
  )

  // "Done" gives way to the start by itself, unless something needs attention
  $effect(() => {
    if (mode !== 'done' || failed.length) return
    const timer = setTimeout(clear, 7000)
    return () => clearTimeout(timer)
  })

  const status = $derived(
    [
      outbox.jobs.length > 1 && t('n_of_m', { n: Math.min(done + 1, outbox.jobs.length), m: outbox.jobs.length }),
      outbox.speed > 0 && speed(outbox.speed),
      left > 3 && t('left', { time: duration(left) }),
    ].filter(Boolean).join(', '),
  )

  function pick(e: Event) {
    const input = e.currentTarget as HTMLInputElement
    send(input.files)
    input.value = '' // so the same photo can be chosen again
  }

  const reason = (j: Job) => {
    const key = `err_${j.error}`
    return t((['err_disk_full', 'err_denied', 'err_unreadable', 'err_stopped'].includes(key) ? key : 'err_other') as Key)
  }

  // ---------------------------------------------------------------- receiving

  // On iOS a photo gets into the library only by being held on the screen, so it is opened. Android saves it like any other file.
  const isPhoto = (f: Item) => !android && /\.(jpe?g|png|gif|webp|heic|heif|avif|bmp|tiff?)$/i.test(f.name)
  const photos = $derived(link.files.filter(isPhoto))
  let shown = $state<number | null>(null)

  const about = (f: Item) =>
    f.stage === 'moving' ? t('of', { done: bytes(f.moved), size: bytes(f.size) })
    : f.stage === 'done' ? t(isPhoto(f) ? 'seen' : 'saved', { size: bytes(f.size) })
    : f.folder ? t('as_zip', { size: bytes(f.size) })
    : bytes(f.size)

  // Chrome has no doubts about these. About the rest it asks first, because a page inside the home network has no encryption.
  const TRUSTED = /\.(txt|css|json|csv|tsv|jpe?g|png|gif|tiff?|ico|webp|avif|aac|midi|ogg|wav|webm|mp3|mp4|m4a|flac|mpeg|mov|wmv)$/i
  const doubted = $derived(android && link.files.some((f) => f.stage !== 'done' && (f.folder || !TRUSTED.test(f.name))))

  const saving = (f: Item) => ({ ...saveFrom(`${fileUrl(f)}?save`), download: f.folder ? `${f.name}.zip` : f.name })
  /** One after another: an archive of photos is of little use on a phone. */
  async function saveEach() {
    const waiting = link.files.filter((f) => f.stage === 'waiting')
    for (const f of waiting.length ? waiting : link.files) {
      const a = Object.assign(document.createElement('a'), saving(f))
      document.body.append(a)
      a.click()
      a.remove()
      await new Promise((r) => setTimeout(r, 600))
    }
  }

  // files that wait to be taken matter more than the big tile
  const small = $derived(link.files.some((f) => f.stage !== 'done') || failed.length > 0)
  let width = $state(innerWidth)
  const size = $derived(Math.round(small ? 124 : Math.min(224, width * 0.54)))

  // ---------------------------------------------------------------- the icon

  const asked = location.hash === '#icon'
  if (asked) history.replaceState(null, '', location.pathname)
  let home = $state(asked)
  async function showHome() {
    // an icon should point to the computer's name, not to today's address
    const better = busy() ? null : await lastingAddress()
    if (better) location.replace(`${better}#icon`)
    else home = true
  }
</script>

<svelte:window bind:innerWidth={width} />

<main>
  <header>
    <Mark word="DROPPER" height={15} />
    <span class={['computer', (mode === 'lost' || mode === 'expired') && 'off']}><bdi>{link.computer}</bdi></span>
  </header>

  <section class="hero" aria-live="polite">
    <Resizing {size}>
      <Plate
        {size}
        level={mode === 'sending' ? (total ? sent / total : 1) : mode === 'done' ? 1 : 0}
        tone={mode === 'lost' || mode === 'expired' ? 'empty' : 'light'}
        icon={mode === 'done' ? 'check' : mode === 'lost' ? 'wifi' : mode === 'expired' ? 'code' : 'up'}
        text={mode === 'sending' ? percent(total ? sent / total : 0) : undefined}
      />
    </Resizing>
    {#if mode === 'expired'}
      <h1>{t('expired')}</h1>
      <p>{t('expired_text')}</p>
    {:else if mode === 'lost'}
      <h1>{t(sending ? 'waiting_link' : 'lost')}</h1>
      <p>{t('lost_text')}</p>
    {:else if mode === 'sending'}
      <h1>{t(outbox.jobs.length > 1 ? 'sending' : 'sending_one')}</h1>
      <p class="num">{status || '\u00a0'}</p>
    {:else if mode === 'done'}
      <h1>{t('done')}</h1>
      <p>{t('done_text', { files: countFiles(done) })}</p>
    {:else}
      <h1>{t('title')}</h1>
    {/if}

    <div class="buttons">
      {#if sending}
        <button class="big" onclick={cancel}>{t('cancel')}</button>
      {:else if mode !== 'expired' && mode !== 'lost'}
        <!-- naming the formats makes iOS hand over JPEG instead of HEIC -->
        <label class="big primary">
          {t('photos')}
          <input
            type="file"
            multiple
            accept={android ? 'image/*,video/*' : 'image/jpeg,image/png,image/gif,video/mp4,video/quicktime'}
            onchange={pick}
          />
        </label>
        <label class="big">{t('files_btn')}<input type="file" multiple onchange={pick} /></label>
      {/if}
    </div>
    {#if mode === 'sending' && left > 8}<p class="note" in:fade>{t('awake')}</p>{/if}
  </section>

  {#if failed.length}
    <ul class="card">
      {#each failed as job (job.key)}
        <li transition:unfold>
          <Plate tone="error" icon="alert" />
          <div class="text">
            <h3 dir="auto">{job.name}</h3>
            <p class="bad">{reason(job)}</p>
          </div>
          <button class="pill" onclick={() => retry(job)}>{t('retry')}</button>
        </li>
      {/each}
    </ul>
  {/if}

  {#if mode !== 'expired'}
    <section class="inbox">
      <h2>{t('inbox')}</h2>
      {#if link.files.length === 0}
        <p class="none">{t('inbox_empty')}</p>
      {:else}
        <ul class="card">
          {#each link.files as f (f.id)}
            <li transition:unfold>
              <Plate
                tone={f.stage === 'waiting' ? 'rest' : 'light'}
                level={f.stage === 'done' ? 1 : f.stage === 'moving' && f.size ? f.moved / f.size : 0}
                icon={glyph(f.kind)}
                text={f.stage === 'moving' ? percent(f.size ? f.moved / f.size : 0) : undefined}
              />
              <div class="text">
                <h3 dir="auto">{f.name}</h3>
                <p class="num">{about(f)}</p>
              </div>
              {#if isPhoto(f)}
                <button class="pill" onclick={() => (shown = photos.findIndex((p) => p.id === f.id))}>{t('open')}</button>
              {:else}
                <a class="pill" {...saving(f)}>{t('save')}</a>
              {/if}
            </li>
          {/each}
        </ul>
        {#if link.files.length > 1}
          {#if android}
            <button class="big all" onclick={saveEach}>{t('save_each')}</button>
          {:else}
            <a class="big all" {...saveFrom('all/DROPPER.zip?save')} download="DROPPER.zip">{t('save_all')}</a>
          {/if}
        {/if}
        {#if doubted}<p class="none hint" in:fade>{t('keep_hint')}</p>{/if}
      {/if}
    </section>
  {/if}

  {#if !standalone && mode !== 'expired' && mode !== 'lost'}
    <footer><button onclick={showHome}>{t('home')}</button></footer>
  {/if}
</main>

{#if shown !== null && photos[shown]}
  <Gallery {photos} start={shown} onclose={() => (shown = null)} />
{/if}
{#if home}<HomeSheet onclose={() => (home = false)} />{/if}

<style>
  main {
    display: flex;
    flex-direction: column;
    max-width: 480px;
    min-height: 100vh;
    min-height: 100svh;
    margin: 0 auto;
    padding: calc(env(safe-area-inset-top) + 16px) 20px calc(env(safe-area-inset-bottom) + 18px);
    background: radial-gradient(130% 420px at 50% 180px, var(--facet-2), transparent);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    min-height: 24px;
    font-size: 15px;
    color: var(--mute);
  }
  .computer {
    position: relative;
    overflow: hidden;
    padding-inline-start: 18px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .computer::before {
    content: '';
    position: absolute;
    top: 6px;
    inset-inline-start: 1px;
    width: 9px;
    height: 9px;
    background: var(--sig-2);
    clip-path: polygon(50% 0, 100% 50%, 50% 100%, 0 50%);
    transition: background 0.3s;
  }
  .computer.off::before {
    background: var(--dim);
  }

  .hero {
    display: grid;
    justify-items: center;
    padding: 34px 0 36px;
    text-align: center;
  }
  h1 {
    margin-top: 26px;
    font-size: 29px;
    font-weight: 400;
    line-height: 1.16;
    text-wrap: balance;
  }
  .hero p {
    max-width: 21em;
    margin-top: 7px;
    color: var(--mute);
    text-wrap: pretty;
  }
  .hero .note {
    margin-top: 16px;
    font-size: 15px;
  }
  .buttons {
    display: grid;
    gap: 11px;
    width: 100%;
    max-width: 340px;
    margin-top: 26px;
  }
  .buttons:empty {
    display: none;
  }
  /* the system menu opens where the field is, so the field is the button */
  input[type='file'] {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    font-size: 0;
  }
  label:focus-within:has(:focus-visible) {
    text-decoration: underline;
    text-underline-offset: 4px;
  }

  h2 {
    margin: 0 0 6px;
    font-size: 20px;
    font-weight: 500;
  }
  .none {
    color: var(--mute);
    text-wrap: pretty;
  }
  .all {
    width: 100%;
  }
  .hint {
    margin-top: 16px;
    font-size: 15px;
  }
  .card {
    margin-bottom: 18px;
  }
  .card + .inbox {
    margin-top: 14px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 70px;
    padding: 12px 0;
    background: linear-gradient(var(--flow), var(--line-solid), var(--hair) 60%, transparent) top / 100% 1px no-repeat;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  h3 {
    display: -webkit-box;
    overflow: hidden;
    font-size: 16.5px;
    font-weight: 500;
    line-height: 1.25;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }
  .text p {
    margin-top: 1px;
    font-size: 14.5px;
    color: var(--mute);
  }
  .text .bad {
    color: var(--danger);
  }

  footer {
    margin-top: auto;
    padding-top: 30px;
    text-align: center;
  }
  footer button {
    padding: 10px 14px;
    color: var(--sig-2);
    font-size: 15.5px;
  }
  footer button:active {
    opacity: 0.6;
  }
</style>
