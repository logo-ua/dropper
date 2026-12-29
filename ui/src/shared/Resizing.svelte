<script lang="ts">
  // A square that grows and shrinks smoothly. Its contents are drawn once at the
  // new size and scaled on the way there, so nothing inside has to follow along.
  import { untrack, type Snippet } from 'svelte'
  import { calm } from './motion'

  let { size, children }: { size: number; children: Snippet } = $props()

  let inner: HTMLElement
  let before = untrack(() => size)
  $effect(() => {
    const from = before
    before = size
    if (from === size || calm()) return
    inner.animate([{ transform: `scale(${from / size})` }, { transform: 'none' }], {
      duration: 500,
      easing: 'cubic-bezier(0.32, 0.72, 0, 1)',
    })
  })
</script>

<div class="outer" style:width="{size}px" style:height="{size}px">
  <div class="inner" style:width="{size}px" style:height="{size}px" bind:this={inner}>{@render children()}</div>
</div>

<style>
  .outer {
    position: relative;
    flex: none;
    transition: width 0.5s cubic-bezier(0.32, 0.72, 0, 1), height 0.5s cubic-bezier(0.32, 0.72, 0, 1);
  }
  .inner {
    position: absolute;
    top: 0;
    left: 0;
    transform-origin: 0 0;
  }
</style>
