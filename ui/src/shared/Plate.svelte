<script lang="ts">
  // A plate that fills with light: the light in it is how much has got through.
  // It is on the phone as well, so the corners are cut in a way every browser knows.
  import { glider } from '../dash/glide'
  import Icon from './Icon.svelte'
  import type { IconName } from './icons'

  let {
    size = 44,
    level = 0,
    tone = 'light',
    icon,
    text,
  }: {
    size?: number
    /** 0 is a dark plate, 1 a lit one. */
    level?: number
    tone?: 'light' | 'still' | 'rest' | 'empty' | 'error' | 'over'
    icon?: IconName
    text?: string
  } = $props()

  // at both ends the bright line leaves the plate
  const height = $derived(level <= 0 ? -0.04 : level >= 1 ? 1.04 : 0.03 + level * 0.94)
  // the light is only moved and stretched, which is left to the graphics card
  const line = $derived(`translateY(${(1 - height) * 100}%)`)
  const fill = $derived(`scaleY(${Math.min(1, Math.max(0, height))})`)
  const far = glider(0.004, 900)
  const glides = $derived(far(height))
  const big = $derived(size > 60)
</script>

<div class={['slab', tone, big && 'big']} style:--s="{size}px" style:--level={tone === 'over' ? height : null}>
  <span class="body"></span>
  {#if tone === 'light' || tone === 'still'}
    <span class={['lamp', glides && 'glides']}><i class="fill" style:transform={fill}></i><i class="line" style:transform={line}></i></span>
  {:else if tone === 'over'}
    <span class="beam"></span>
  {/if}
  <span class="face">
    {#if text}<span class="num">{text}</span>
    {:else if icon}<Icon name={icon} size={Math.round(size * (big ? 0.34 : 0.5))} />{/if}
  </span>
</div>

<style>
  @property --level {
    syntax: '<number>';
    inherits: true;
    initial-value: 0;
  }

  .slab {
    --cut: calc(var(--s) * 0.24);
    --surface: calc(var(--s) * (1 - var(--level)));
    position: relative;
    width: var(--s);
    height: var(--s);
    flex: none;
    overflow: hidden;
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
    direction: ltr;
    /* only a thin edge of this is seen */
    background: linear-gradient(135deg, var(--sig-2), var(--sig-0) 60%, var(--line-solid));
    color: var(--sig-3);
    font-size: calc(var(--s) * 0.29);
    font-weight: 500;
  }
  /* in Hebrew everything begins on the right, the corners too; what is written stays */
  :global([dir='rtl']) .slab {
    transform: scaleX(-1);
  }
  :global([dir='rtl']) .face {
    transform: scaleX(-1);
  }
  .big {
    --cut: calc(var(--s) * 0.15);
    font-size: calc(var(--s) * 0.26);
    font-weight: 300;
  }
  .body,
  .lamp,
  .beam {
    position: absolute;
    inset: 1px;
    clip-path: polygon(
      calc(var(--cut) - 0.4px) 0,
      100% 0,
      100% calc(100% - var(--cut) + 0.4px),
      calc(100% - var(--cut) + 0.4px) 100%,
      0 100%,
      0 calc(var(--cut) - 0.4px)
    );
  }
  .body {
    background: linear-gradient(135deg, var(--facet-4), var(--facet-1) 58%, var(--deep));
  }
  .lamp {
    opacity: 0.9;
  }
  .fill,
  .line {
    position: absolute;
    inset: 0;
  }
  .glides > i {
    transition: transform 0.9s cubic-bezier(0.3, 0.7, 0.2, 1);
  }
  .fill {
    background: linear-gradient(0deg, var(--sig-0), var(--sig-1));
    transform-origin: 0 100%;
  }
  .line {
    background: linear-gradient(var(--sig-2), var(--sig-2)) top / 100% 1px no-repeat;
  }
  .big .line {
    background: linear-gradient(90deg, var(--sig-2), #fff 60%, var(--sig-3)) top / 100% 2px no-repeat;
  }
  /* what the line throws on the dark above it */
  .big .line::before {
    content: '';
    position: absolute;
    inset: calc(var(--s) * -0.1) 0 100%;
    background: linear-gradient(0deg, var(--glow), transparent);
  }
  .face {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: #fff;
    text-shadow: 0 0 5px rgb(0 0 0 / 0.5);
  }
  .rest,
  .still {
    background: var(--line-solid);
  }
  .rest .face,
  .still .face {
    color: var(--mute);
  }
  .still .fill {
    background: linear-gradient(0deg, var(--track), var(--line-solid));
  }
  .still .line {
    display: none;
  }
  .empty {
    background: var(--line-solid);
  }
  .empty .face {
    color: var(--dim);
  }
  /* rises over the tile with the code and leaves a dark plate behind */
  .over .body {
    background:
      linear-gradient(135deg, var(--facet-4), var(--facet-1) 58%, var(--deep));
    -webkit-mask: linear-gradient(#000, #000) 0 100% / 100% calc(100% * var(--level)) no-repeat;
    mask: linear-gradient(#000, #000) 0 100% / 100% calc(100% * var(--level)) no-repeat;
  }
  .over {
    background: none;
    transition: --level 0.9s cubic-bezier(0.3, 0.7, 0.2, 1);
  }
  .over .beam {
    background: linear-gradient(90deg, var(--sig-2), #fff 60%, var(--sig-3)) 0 var(--surface) / 100% 3px no-repeat;
    opacity: 1;
  }
  .error {
    background: rgb(255 106 94 / 0.62);
  }
  .error .body {
    background: #240e0d;
  }
  .error .face {
    color: var(--danger);
  }
</style>
