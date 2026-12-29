<script lang="ts">
  // Photos on a black ground, one screen each: swipe between them, hold one to
  // save it. That is the only way from a plain web page into the photo library.
  import Icon from '../shared/Icon.svelte'
  import { fade } from '../shared/motion'
  import type { Item } from '../shared/types'
  import { fileUrl, saveFrom } from './link.svelte'
  import { t } from './i18n.svelte'

  let { photos, start, onclose }: { photos: Item[]; start: number; onclose: () => void } = $props()

  let strip: HTMLElement
  // svelte-ignore state_referenced_locally
  let at = $state(start)
  let broken = $state<number[]>([])
  let loaded = $state<number[]>([])
  const current = $derived(photos[Math.min(at, photos.length - 1)])

  // on the screen means on the phone: the computer may tick it off
  const told = new Set<number>()
  $effect(() => {
    const id = current?.id
    if (id === undefined || told.has(id) || !loaded.includes(id)) return
    told.add(id)
    void fetch(`out/${id}`, { method: 'POST' }).catch(() => told.delete(id))
  })

  $effect(() => {
    strip.scrollLeft = start * strip.clientWidth
    document.documentElement.style.overflow = 'hidden'
    return () => (document.documentElement.style.overflow = '')
  })
  const near = (i: number) => Math.abs(i - at) <= 1
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />

<div class="gallery" role="dialog" aria-modal="true" aria-label={current?.name} transition:fade>
  <div class="strip" dir="ltr" bind:this={strip} onscroll={() => (at = Math.round(strip.scrollLeft / strip.clientWidth))}>
    {#each photos as photo, i (photo.id)}
      <div class="page">
        {#if broken.includes(photo.id)}
          <p dir="auto">{t('cannot_show')}</p>
        {:else if near(i)}
          <img src={fileUrl(photo)} alt={photo.name} onload={() => loaded.push(photo.id)} onerror={() => broken.push(photo.id)} />
        {/if}
      </div>
    {/each}
  </div>

  <button class="close" aria-label={t('close')} onclick={onclose}><Icon name="x" size={16} /></button>
  <div class="below">
    {#if current && !broken.includes(current.id)}<p>{t('hold')}</p>{/if}
    {#if current}
      <a class="pill" {...saveFrom(`${fileUrl(current)}?save`)} download={current.name}>{t('to_files')}</a>
    {/if}
  </div>
</div>

<style>
  .gallery {
    position: fixed;
    inset: 0;
    z-index: 10;
    display: flex;
    flex-direction: column;
    background: #000;
    color: #fff;
  }
  .strip {
    display: flex;
    flex: 1;
    min-height: 0;
    overflow-x: auto;
    overflow-y: hidden;
    scroll-snap-type: x mandatory;
    scrollbar-width: none;
  }
  .strip::-webkit-scrollbar {
    display: none;
  }
  .page {
    display: grid;
    flex: 0 0 100%;
    min-width: 0;
    place-items: center;
    overflow: hidden;
    scroll-snap-align: center;
    scroll-snap-stop: always;
  }
  img {
    display: block;
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
  }
  .page p {
    max-width: 17em;
    text-align: center;
    color: var(--mute);
  }
  .close {
    position: absolute;
    top: calc(env(safe-area-inset-top) + 12px);
    inset-inline-end: 16px;
    display: grid;
    width: 40px;
    height: 40px;
    place-items: center;
    clip-path: polygon(11px 0, 100% 0, 100% calc(100% - 11px), calc(100% - 11px) 100%, 0 100%, 0 11px);
    background: var(--facet-4);
  }
  .below {
    display: grid;
    justify-items: center;
    gap: 14px;
    padding: 16px 20px calc(env(safe-area-inset-bottom) + 20px);
    text-align: center;
    text-wrap: balance;
  }
</style>
