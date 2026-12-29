<script lang="ts">
  import { bytes, percent } from '../../shared/format'
  import { glyph } from '../../shared/icons'
  import Icon from '../../shared/Icon.svelte'
  import type { Item } from '../../shared/types'
  import Plate from '../../shared/Plate.svelte'
  import { app, attempt, openItem } from '../app.svelte'
  import { bridge } from '../bridge'
  import { t, type Key } from '../i18n.svelte'

  let { item, onmenu }: { item: Item; onmenu: (x: number, y: number) => void } = $props()

  const part = $derived(item.size ? item.moved / item.size : 0)
  const half = $derived(item.stage === 'moving' || (item.stage === 'waiting' && item.way === 'in'))
  const size = $derived(bytes(item.size))
  const status = $derived.by(() => {
    switch (item.stage) {
      case 'moving':
        return t('of', { done: bytes(item.moved), size })
      case 'done':
        return t(item.way === 'in' ? 'got' : 'out_done', { size })
      case 'failed': {
        const key = `err_${item.error}` as Key
        return t(['disk_full', 'denied', 'gone', 'lost'].includes(item.error ?? '') ? key : 'err_other')
      }
      default:
        return item.way === 'in' ? t('in_paused') : t(app.phones.length ? 'out_waiting' : 'out_later', { size })
    }
  })
  const got = $derived(item.way === 'in' && item.stage === 'done')
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<li
  ondblclick={() => (got || item.way === 'out') && openItem(item)}
  oncontextmenu={(e) => {
    e.preventDefault()
    e.stopPropagation()
    onmenu(e.clientX, e.clientY)
  }}
>
  <Plate
    size={38}
    tone={item.stage === 'failed' ? 'error' : item.stage === 'waiting' ? (item.way === 'in' ? 'still' : 'rest') : 'light'}
    level={item.stage === 'done' ? 1 : half ? part : 0}
    icon={item.stage === 'failed' ? 'alert' : glyph(item.kind)}
    text={half ? percent(part) : undefined}
  />
  <div class="text">
    <h3 dir="auto" title={item.name}>{item.name}</h3>
    <p class={['num', item.stage === 'failed' && 'bad']}>{status}</p>
  </div>
  <div class="tools" role="presentation" ondblclick={(e) => e.stopPropagation()}>
    {#if got}
      <button class="round" aria-label={t('reveal')} title={t('reveal')} onclick={() => attempt(bridge.reveal(item.id))}>
        <Icon name="folder" size={16} />
      </button>
    {/if}
    <button
      class="round drop"
      aria-label={t(half ? 'stop' : 'dismiss')}
      title={t(half ? 'stop' : 'dismiss')}
      onclick={() => attempt(bridge.dismiss(item.id))}
    >
      <Icon name="x" size={12} />
    </button>
  </div>
</li>

<style>
  li {
    position: relative;
    display: grid;
    grid-template-columns: 38px minmax(0, 1fr) auto;
    align-items: center;
    gap: 14px;
    height: 60px;
    padding-inline: 20px 6px;
  }
  li + :global(li) {
    background: linear-gradient(var(--flow), transparent 58px, var(--line) 100px, var(--line) 78%, transparent) top / 100% 1px no-repeat;
  }
  li:hover {
    background: linear-gradient(var(--flow), var(--fill), transparent 96%);
  }
  h3 {
    overflow: hidden;
    font-size: 14.5px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  p {
    margin-top: 1px;
    overflow: hidden;
    font-size: 13px;
    color: var(--mute);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bad {
    color: var(--danger);
  }
  .tools {
    display: flex;
  }
  /* takes no room until it is wanted */
  .drop {
    width: 0;
    overflow: hidden;
    opacity: 0;
  }
  li:hover .drop,
  .drop:focus-visible {
    width: 32px;
    opacity: 1;
  }
</style>
