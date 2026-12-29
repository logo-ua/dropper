<script lang="ts">
  // The one big thing in the window: the code to scan. When a phone arrives a
  // light goes over it and leaves the place to drop files.
  import { untrack } from 'svelte'
  import { duration, percent, speed } from '../../shared/format'
  import { calm, fade } from '../../shared/motion'
  import Resizing from '../../shared/Resizing.svelte'
  import Plate from '../../shared/Plate.svelte'
  import { allow, app, attempt, batchItems, batchTotals, choose } from '../app.svelte'
  import { bridge } from '../bridge'
  import { files, t } from '../i18n.svelte'
  import Code from './Code.svelte'

  const now = $derived(batchTotals())
  const moving = $derived(app.batch.moving)
  const finished = $derived(!moving && app.batch.ids.length > 0 && now.done > 0)
  const here = $derived((app.phones.length > 0 && !app.code) || moving || finished)
  const part = $derived(now.size > 0 ? now.moved / now.size : 1)
  const left = $derived(app.batch.speed > 0 ? (now.size - now.moved) / app.batch.speed : 0)

  // code -> sweep (a line of light rises over the code) -> plate (and leaves it behind)
  let phase = $state<'code' | 'sweep' | 'plate'>(app.phones.length ? 'plate' : 'code')
  let risen = $state(false)
  $effect(() => {
    if (!here) {
      phase = 'code'
      risen = false
      return
    }
    if (untrack(() => phase) === 'plate') return
    phase = 'sweep'
    // it has to be there before it can rise
    const start = setTimeout(() => (risen = true), 40)
    const end = setTimeout(() => (phase = 'plate'), calm() ? 0 : 800)
    return () => {
      clearTimeout(start)
      clearTimeout(end)
    }
  })

  const crowded = $derived(app.items.length > 0)
  const size = $derived(phase !== 'plate' ? (crowded ? 200 : 240) : crowded ? 132 : 208)

  const level = $derived(
    phase === 'code' ? 0
    : phase === 'sweep' ? Number(risen)
    : finished ? 1
    : app.dragging ? 0.6
    : moving ? part
    : 0,
  )

  const title = $derived(
    app.dragging ? t('drop')
    : moving ? t(now.incoming && now.outgoing ? 'out_many' : now.incoming ? (now.count > 1 ? 'in_many' : 'in_one') : now.count > 1 ? 'out_many' : 'out_one')
    : finished ? t('done')
    : phase !== 'code' ? (app.phones.length > 1 ? t('linked_n', { n: app.phones.length }) : t('linked', { name: app.phones[0] ?? 'iPhone' }))
    : app.url ? t('scan')
    : t('no_network'),
  )
  const text = $derived(
    app.dragging ? t('drop_text')
    : moving
      ? [
          now.count > 1 && t('n_of_m', { n: Math.min(now.done + 1, now.count), m: now.count }),
          app.batch.speed > 0 && speed(app.batch.speed),
          left > 3 && t('left', { time: duration(left) }),
        ].filter(Boolean).join(', ') || '\u00a0'
    : finished ? t(now.incoming ? 'done_in' : now.done > 1 ? 'done_out' : 'done_out_one', { files: files(now.done) })
    : phase !== 'code' ? t('linked_text')
    : t(app.url ? 'scan_text' : 'no_network_text'),
  )

  function openFolder() {
    const got = batchItems().filter((i) => i.way === 'in' && i.stage === 'done')
    void attempt(got.length === 1 ? bridge.reveal(got[0].id) : bridge.openInbox())
  }
</script>

<section class={['stage', app.dragging && 'dragging']}>
  <div class={['frame', phase === 'code' && app.url && 'aim']}>
    <Resizing {size}>
      {#if phase !== 'plate'}
        <div class="code" out:fade={{ duration: 0 }} in:fade={{ duration: 300 }}>
          {#if app.url}
            <Code text={app.url} {size} label={t('scan')} />
          {:else}
            <Plate {size} tone="empty" icon="wifi" />
          {/if}
        </div>
      {/if}
      {#if phase !== 'code'}
        <button class="plate-button" aria-label={t('choose')} onclick={choose}>
          <Plate
            {size}
            {level}
            tone={phase === 'sweep' ? 'over' : 'light'}
            icon={phase === 'sweep' ? undefined : finished ? 'check' : 'down'}
            text={moving && phase === 'plate' && !app.dragging ? percent(part) : undefined}
          />
        </button>
      {/if}
    </Resizing>
  </div>

  <div class="words" aria-live="polite">
    <h1>{title}</h1>
    <p class="num">{text}</p>
  </div>

  <div class="actions">
    {#if app.dragging || moving}
      <!-- nothing to press now -->
    {:else if finished && now.incoming}
      <button class="btn primary tall" onclick={openFolder}>{t('open_folder')}</button>
    {:else if phase !== 'code'}
      <button class="btn primary tall" onclick={choose}>{t('choose')}</button>
    {:else if app.firewall === 'blocked' || app.firewall === 'missing'}
      <p class="blocked">{t('blocked')}</p>
      <button class="btn primary tall" onclick={allow}>{t('allow')}</button>
    {:else}
      <button class="link" onclick={() => (app.sheet = 'help')}>{t('trouble')}</button>
    {/if}
  </div>
</section>

<style>
  .stage {
    display: grid;
    justify-items: center;
    padding: 0 28px;
    text-align: center;
  }
  .frame {
    position: relative;
    transition: transform 0.4s var(--spring);
  }
  /* four corners, as in the finder of a camera */
  .frame::before {
    --l: 22px;
    --w: 2px;
    --c: var(--sig-2);
    content: '';
    position: absolute;
    inset: -13px;
    background:
      linear-gradient(var(--c) 0 0) 0 0 / var(--l) var(--w),
      linear-gradient(var(--c) 0 0) 0 0 / var(--w) var(--l),
      linear-gradient(var(--c) 0 0) 100% 0 / var(--l) var(--w),
      linear-gradient(var(--c) 0 0) 100% 0 / var(--w) var(--l),
      linear-gradient(var(--c) 0 0) 0 100% / var(--l) var(--w),
      linear-gradient(var(--c) 0 0) 0 100% / var(--w) var(--l),
      linear-gradient(var(--c) 0 0) 100% 100% / var(--l) var(--w),
      linear-gradient(var(--c) 0 0) 100% 100% / var(--w) var(--l);
    background-repeat: no-repeat;
    opacity: 0;
    transform: scale(1.06);
    transition: opacity 0.3s, transform 0.5s var(--spring);
    pointer-events: none;
  }
  .aim::before {
    opacity: 1;
    transform: none;
  }
  .code,
  .plate-button {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
  }
  .plate-button {
    filter: drop-shadow(0 0 22px color-mix(in srgb, var(--sig-0) 34%, transparent));
  }
  .plate-button:hover {
    filter: drop-shadow(0 0 26px color-mix(in srgb, var(--sig-1) 62%, transparent));
  }
  .dragging .frame {
    transform: scale(1.06);
  }
  h1 {
    margin-top: 32px;
    font-size: 25px;
    font-weight: 400;
    line-height: 1.2;
    text-wrap: balance;
  }
  .words p {
    max-width: 300px;
    margin: 7px auto 0;
    font-size: 14.5px;
    color: var(--mute);
    text-wrap: balance;
  }
  .actions {
    display: grid;
    justify-items: center;
    align-content: start;
    gap: 12px;
    min-height: 38px;
    margin-top: 20px;
  }
  .actions .link {
    padding: 4px 8px;
    font-size: 14.5px;
  }
  .blocked {
    max-width: 290px;
    font-size: 14.5px;
    color: var(--danger);
    text-wrap: balance;
  }
</style>
