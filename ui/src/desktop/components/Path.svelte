<script lang="ts">
  // Shortens a path in the middle so the last folder always stays readable.
  let { path }: { path: string } = $props()
  const cut = $derived.by(() => {
    const clean = path.replace(/[\\/]+$/, '')
    const at = Math.max(clean.lastIndexOf('\\'), clean.lastIndexOf('/'))
    return at < 3 ? ['', path] : [clean.slice(0, at), clean.slice(at)]
  })
</script>

<span class="path" dir="ltr" title={path}><span>{cut[0]}</span><span>{cut[1]}</span></span>

<style>
  .path {
    display: flex;
    min-width: 0;
  }
  :global([dir='rtl']) .path {
    justify-content: flex-end;
  }
  .path span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }
  .path span:last-child {
    flex: 0 0 auto;
    max-width: 100%;
  }
</style>
