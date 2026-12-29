<script lang="ts">
  // The QR code. It stays dark on white, and the three corner frames stay
  // square: strict readers give up on anything else.
  import { encode } from 'uqr'

  let { text, size, label }: { text: string; size: number; label: string } = $props()

  const code = $derived(encode(text, { ecc: 'M', border: 0 }))
  const n = $derived(code.size)

  const path = $derived.by(() => {
    const corner = (x: number, y: number) => (x < 7 && y < 7) || (x >= n - 7 && y < 7) || (x < 7 && y >= n - 7)
    const on = (x: number, y: number) => x >= 0 && y >= 0 && x < n && y < n && code.data[y][x] && !corner(x, y)
    let d = ''
    for (let y = 0; y < n; y++) {
      for (let x = 0; x < n; x++) {
        if (!on(x, y)) continue
        // the corners of a dot are cut where it has no neighbours
        const r = 0.3
        const [up, right, below, before] = [on(x, y - 1), on(x + 1, y), on(x, y + 1), on(x - 1, y)]
        const [a, b, c, e] = [up || before, up || right, below || right, below || before].map((joined) => (joined ? 0 : r))
        d += `M${x + a} ${y}H${x + 1 - b}L${x + 1} ${y + b}V${y + 1 - c}L${x + 1 - c} ${y + 1}H${x + e}L${x} ${y + 1 - e}V${y + a}z`
      }
    }
    return d
  })
  const marks = $derived([[0, 0], [n - 7, 0], [0, n - 7]])
</script>

<div class="tile" style:width="{size}px" style:height="{size}px">
  <svg viewBox="0 0 {n} {n}" role="img" aria-label={label} shape-rendering="geometricPrecision">
    <path d={path} />
    {#each marks as [x, y] (`${x} ${y}`)}
      <rect class="ring" x={x + 0.5} y={y + 0.5} width="6" height="6" />
      <rect x={x + 2} y={y + 2} width="3" height="3" />
    {/each}
  </svg>
</div>

<style>
  .tile {
    display: grid;
    flex: none;
    place-items: center;
    background: #fff;
    box-shadow: 0 0 44px -6px color-mix(in srgb, var(--sig-1) 60%, transparent);
  }
  @supports (corner-shape: bevel) {
    .tile {
      corner-shape: bevel;
      border-start-start-radius: 9%;
      border-end-end-radius: 9%;
    }
  }
  svg {
    display: block;
    /* the empty margin that a reader needs is four dots wide */
    width: 80%;
    height: 80%;
    fill: #04101f;
  }
  .ring {
    fill: none;
    stroke: #04101f;
    stroke-width: 1;
  }
</style>
