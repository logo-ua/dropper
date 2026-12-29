<script lang="ts">
  import Icon from '../shared/Icon.svelte'
  import { calm, fade } from '../shared/motion'
  import { t } from './i18n.svelte'
  import { android } from './link.svelte'

  let { onclose }: { onclose: () => void } = $props()

  const rise = (_: Element) => ({
    duration: calm() ? 0 : 420,
    easing: (k: number) => 1 - (1 - k) ** 4,
    css: (k: number) => `transform: translateY(${(1 - k) * 100}%)`,
  })
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />

<div class="scrim" role="presentation" onclick={onclose} transition:fade></div>
<div class="sheet" role="dialog" aria-modal="true" aria-label={t(android ? 'home_title_a' : 'home_title')} transition:rise>
  <h2>{t(android ? 'home_title_a' : 'home_title')}</h2>
  <ol>
    <li><span class="sign"><Icon name={android ? 'dots' : 'share'} size={20} /></span>{t(android ? 'home_menu' : 'home_share')}</li>
    <li><img class="sign" src="./icon-180.png" alt="" />{t(android ? 'home_add_a' : 'home_add')}</li>
  </ol>
  <p>{t('home_note')}</p>
  <button class="big" onclick={onclose}>{t('close')}</button>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 10;
    background: var(--veil);
  }
  .sheet {
    position: fixed;
    inset: auto 0 0;
    z-index: 11;
    max-width: 480px;
    margin: 0 auto;
    padding: 28px 24px calc(env(safe-area-inset-bottom) + 20px);
    background:
      linear-gradient(90deg, var(--line-solid), var(--horizon) 50%, var(--line-solid)) top / 100% 1px no-repeat,
      radial-gradient(90% 200px at 50% 0, var(--facet-4), transparent),
      var(--panel);
  }
  h2 {
    font-size: 24px;
    font-weight: 500;
  }
  ol {
    margin: 18px 0 16px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 15px;
    padding: 9px 0;
  }
  .sign {
    display: grid;
    width: 42px;
    height: 42px;
    flex: none;
    place-items: center;
    clip-path: polygon(10px 0, 100% 0, 100% calc(100% - 10px), calc(100% - 10px) 100%, 0 100%, 0 10px);
    background: var(--facet-4);
    color: var(--sig-3);
  }
  img.sign {
    clip-path: none;
    background: none;
    border-radius: 22%;
  }
  p {
    font-size: 15.5px;
    color: var(--mute);
    text-wrap: pretty;
  }
  .big {
    width: 100%;
    margin-top: 22px;
  }
</style>
