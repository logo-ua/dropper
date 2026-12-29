<script lang="ts">
  import Sheet from '../../dash/Sheet.svelte'
  import SheetHead from '../../dash/SheetHead.svelte'
  import Sign from '../../dash/Sign.svelte'
  import { allow, app, attempt } from '../app.svelte'
  import { bridge } from '../bridge'
  import { t } from '../i18n.svelte'

  const close = () => (app.sheet = null)
</script>

<Sheet label={t('h_title')} width={380} onclose={close}>
  <SheetHead title={t('h_title')} onclose={close} />
  <div class="body scroll">
    <h3>{t('h_network')}</h3>
    <p>{t('h_network_text')}</p>

    <h3>{t('h_ask')}</h3>
    <p>{t('h_ask_text')}</p>

    <h3>{t('h_vpn')}</h3>
    <p>{t('h_vpn_text')}</p>

    {#if app.addresses.length > 1}
      <h3>{t('h_address')}</h3>
      <p>{t('h_address_text')}</p>
      <ul>
        {#each app.addresses as a (a.ip)}
          <li>
            <button aria-pressed={a.ip === app.ip} onclick={() => attempt(bridge.useAddress(a.ip))}>
              <span class="name" dir="auto">{a.name}</span><span class="num" dir="ltr">{a.ip}</span>
              <span class="tick">{#if a.ip === app.ip}<Sign name="check" size={13} />{/if}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}

    <h3>{t('h_firewall')}</h3>
    <p class={[(app.firewall === 'blocked' || app.firewall === 'missing') && 'bad']}>
      {t(app.firewall === 'open' ? 'h_open' : app.firewall === 'unknown' ? 'h_unknown' : 'h_blocked')}
    </p>
    {#if app.firewall !== 'open'}
      <button class="btn primary" onclick={allow}>{t('allow')}</button>
    {/if}
    <p class="more">{t('h_other')}</p>
  </div>
</Sheet>

<style>
  .body {
    padding-block: 0 24px;
    padding-inline: 28px 16px;
  }
  h3:first-child {
    margin-top: 6px;
  }
  h3 {
    margin-top: 17px;
    font-size: 15px;
    font-weight: 550;
    color: var(--sig-3);
  }
  p {
    margin-top: 3px;
    color: var(--mute);
    font-size: 14px;
    text-wrap: pretty;
  }
  .bad {
    color: var(--danger);
  }
  .btn {
    margin-top: 12px;
  }
  .more {
    margin-top: 12px;
  }
  ul {
    margin-top: 10px;
  }
  li {
    background: linear-gradient(var(--flow), var(--line-solid), var(--line) 60%, transparent) top / 100% 1px no-repeat;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 42px;
    padding-inline: 12px 8px;
    text-align: start;
  }
  li button:hover {
    background: linear-gradient(var(--flow), var(--fill), transparent);
  }
  li button[aria-pressed='true'] {
    background: var(--lit);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li .num {
    color: var(--mute);
  }
  .tick {
    display: grid;
    width: 14px;
    color: var(--sig-2);
  }
</style>
