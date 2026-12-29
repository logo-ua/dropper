<script lang="ts">
  import Select from '../../dash/Select.svelte'
  import Sheet from '../../dash/Sheet.svelte'
  import SheetHead from '../../dash/SheetHead.svelte'
  import { languages } from '../../dash/speech.svelte'
  import Switch from '../../dash/Switch.svelte'
  import { app, attempt, newCode, save } from '../app.svelte'
  import { bridge } from '../bridge'
  import { t } from '../i18n.svelte'
  import Path from './Path.svelte'

  const s = $derived(app.settings)
  const close = () => (app.sheet = null)

  async function folder() {
    const f = await attempt(bridge.pickFolder(s.folder))
    if (f) await save({ folder: f })
  }
</script>

{#snippet flag(key: 'autostart' | 'background' | 'notify', label: string, hint = '')}
  <div class="set">
    <span class="label"><span>{label}</span>{#if hint}<small>{hint}</small>{/if}</span>
    <Switch {label} on={s[key]} onchange={(v) => save({ [key]: v })} />
  </div>
{/snippet}

<Sheet label={t('settings')} width={380} onclose={close}>
  <SheetHead title={t('settings')} onclose={close} />
  <div class="body scroll">
    <div class="set">
      <span class="label">{t('language')}</span>
      <Select label={t('language')} options={languages} value={s.language} onchange={(language) => save({ language })} />
    </div>
    <div class="set">
      <span class="label"><span>{t('s_folder')}</span><small><Path path={s.folder} /></small></span>
      <button class="btn" onclick={folder}>{t('change')}</button>
    </div>
    {@render flag('notify', t('s_notify'))}
    {@render flag('background', t('background'), t('background_hint'))}
    {@render flag('autostart', t('autostart'))}
    <div class="set">
      <span class="label"><span>{t('s_code')}</span><small>{t('s_code_hint')}</small></span>
      <button class="btn" onclick={newCode}>{t('s_replace')}</button>
    </div>
  </div>
</Sheet>

<style>
  .body {
    padding-block: 0 20px;
    padding-inline: 14px 4px;
  }
  small {
    min-width: 0;
  }
</style>
