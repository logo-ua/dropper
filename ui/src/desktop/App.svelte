<script lang="ts">
  import About from '../dash/About.svelte'
  import Caption from '../dash/Caption.svelte'
  import Mark from '../dash/Mark.svelte'
  import Menu, { type Entry } from '../dash/Menu.svelte'
  import MenuButton from '../dash/MenuButton.svelte'
  import Icon from '../shared/Icon.svelte'
  import { calm, fade, unfold } from '../shared/motion'
  import type { Item } from '../shared/types'
  import { app, attempt, choose, openItem, paste, start } from './app.svelte'
  import { bridge } from './bridge'
  import HelpSheet from './components/HelpSheet.svelte'
  import Row from './components/Row.svelte'
  import SettingsSheet from './components/SettingsSheet.svelte'
  import Stage from './components/Stage.svelte'
  import { t } from './i18n.svelte'
  import { grab } from './window'

  void start()

  let menu = $state.raw<{ entries: Entry[]; x: number; y: number } | null>(null)
  const busy = $derived(app.batch.moving)

  function mainMenu(x: number, y: number) {
    menu = {
      x,
      y,
      entries: [
        { label: `${t('choose')}…`, keys: 'Ctrl+O', run: () => void choose() },
        { label: t('paste'), keys: 'Ctrl+V', run: () => void paste() },
        { line: true },
        { label: t('inbox'), run: () => void attempt(bridge.openInbox()) },
        {
          label: t('clear'),
          disabled: !app.items.some((i) => i.stage === 'done' || i.stage === 'failed'),
          run: () => void attempt(bridge.clear()),
        },
        { line: true },
        { label: t('h_title'), keys: 'F1', run: () => (app.sheet = 'help') },
        { label: `${t('settings')}…`, keys: 'Ctrl+,', run: () => (app.sheet = 'settings') },
        { label: t('about'), run: () => (app.sheet = 'about') },
        { line: true },
        { label: t('quit'), run: () => bridge.quit() },
      ],
    }
  }

  function itemMenu(i: Item, x: number, y: number) {
    const local = i.way === 'out' || i.stage === 'done'
    const running = i.stage === 'moving' || (i.stage === 'waiting' && i.way === 'in')
    menu = {
      x,
      y,
      entries: [
        { label: t('open'), disabled: !local, run: () => openItem(i) },
        { label: t('reveal'), disabled: !local, run: () => void attempt(bridge.reveal(i.id)) },
        { line: true },
        { label: t(running ? 'stop' : 'dismiss'), run: () => void attempt(bridge.dismiss(i.id)) },
      ],
    }
  }

  // Shortcuts of the browser engine inside: reload, print, find, caret mode…
  const foreign = (e: KeyboardEvent) =>
    ['F3', 'F5', 'F7'].includes(e.key) || (e.ctrlKey && ['KeyR', 'KeyP', 'KeyF', 'KeyG', 'KeyJ', 'KeyU', 'KeyS'].includes(e.code))

  function key(e: KeyboardEvent) {
    if (foreign(e)) return e.preventDefault()
    if (e.key === 'Escape') {
      if (menu) menu = null
      else if (app.sheet) app.sheet = null
      else if (app.code) app.code = false
      return
    }
    if (app.sheet || menu) return
    if (e.key === 'F1') app.sheet = 'help'
    else if (e.ctrlKey && !e.altKey && e.code === 'KeyO') void choose()
    else if (e.ctrlKey && !e.altKey && e.code === 'KeyV') void paste()
    else if (e.ctrlKey && !e.altKey && e.code === 'Comma') app.sheet = 'settings'
    else return
    e.preventDefault()
  }

  const float = (_: Element, { duration = 220 } = {}) => ({
    duration: calm() ? 0 : duration,
    css: (k: number) => `opacity: ${k}; transform: translateY(${(k - 1) * 10}px)`,
  })
</script>

<svelte:window onkeydown={key} oncontextmenu={(e) => e.preventDefault()} />

{#if app.ready}
  <main class={[app.items.length > 0 && 'crowded']}>
    <header role="presentation" onmousedown={grab}>
      <span class="name"><MenuButton onopen={mainMenu} /><Mark word="DROPPER" height={14} /></span>
      {#if app.phones.length > 0 && !busy}
        <button
          class="round"
          aria-label={t(app.code ? 'back_code' : 'code')}
          title={t(app.code ? 'back_code' : 'code')}
          aria-pressed={app.code}
          onclick={() => (app.code = !app.code)}><Icon name={app.code ? 'x' : 'code'} size={app.code ? 13 : 17} /></button
        >
      {/if}
    </header>

    <div class="upper" role="presentation" onmousedown={grab}><Stage /></div>

    {#if app.items.length > 0}
      <ul class="scroll">
        {#each app.items as item (item.id)}
          <div transition:unfold><Row {item} onmenu={(x, y) => itemMenu(item, x, y)} /></div>
        {/each}
      </ul>
    {/if}
  </main>

  <Caption focused={app.focused} />
  {#if app.sheet === 'settings'}<SettingsSheet />{/if}
  {#if app.sheet === 'help'}<HelpSheet />{/if}
  {#if app.sheet === 'about'}<About version={app.version} onclose={() => (app.sheet = null)} />{/if}
  {#if menu}<Menu entries={menu.entries} x={menu.x} y={menu.y} onclose={() => (menu = null)} />{/if}

  <div class="toasts" aria-live="polite">
    {#each app.toasts as toast (toast.id)}
      <p class="plate" in:float out:fade>{toast.text}</p>
    {/each}
  </div>
{/if}

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100%;
    background:
      radial-gradient(120% 58% at 50% 108%, var(--facet-4), transparent 72%),
      radial-gradient(90% 46% at 50% 34%, color-mix(in srgb, var(--facet-2) 70%, transparent), transparent),
      var(--void);
  }
  header {
    display: flex;
    align-items: center;
    flex: none;
    height: 48px;
    /* the window buttons take the corner */
    padding-inline: 8px 98px;
  }
  .name {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 9px;
  }
  .upper {
    display: grid;
    flex: 1;
    align-content: center;
    min-height: 0;
    padding-bottom: 40px;
  }
  .crowded .upper {
    flex: none;
    padding: 12px 0 22px;
  }
  ul {
    flex: 1;
    min-height: 0;
    padding: 6px 0 12px;
    background: linear-gradient(90deg, var(--line-solid), var(--horizon) 50%, var(--line-solid)) top / 100% 1px no-repeat;
  }
  .toasts {
    position: fixed;
    inset: 54px 0 auto;
    z-index: 70;
    display: grid;
    justify-items: center;
    gap: 8px;
    pointer-events: none;
  }
  .toasts p {
    position: relative;
    max-width: 88%;
    padding: 9px 18px;
    text-align: center;
  }
  @supports (corner-shape: bevel) {
    .toasts p {
      corner-shape: bevel;
      border-start-start-radius: 11px;
      border-end-end-radius: 11px;
    }
  }
</style>
