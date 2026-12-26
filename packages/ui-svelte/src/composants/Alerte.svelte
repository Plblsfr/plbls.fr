<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import type { Ton } from '../lib/types'

  type Props = {
    ton?: Ton
    icone?: IconName | false
    titre?: string
    class?: string
    children: Snippet
    action?: Snippet
  }

  const ICONES: Record<Ton, IconName> = { info: 'info', ok: 'ok', attention: 'alerte', danger: 'alerte' }
  const CLASSES: Record<Ton, string> = { info: 'info', ok: 'ok', attention: 'att', danger: 'dgr' }

  let { ton = 'info', icone, titre, class: classe = '', children, action }: Props = $props()
  const symbole = $derived(icone === false ? null : (icone ?? ICONES[ton]))
</script>

<div class="v-alert {CLASSES[ton]} {classe}" role={ton === 'danger' ? 'alert' : 'status'}>
  {#if symbole}<span class="alerte-icone" aria-hidden="true"><Icon name={symbole} size={18} /></span>{/if}
  <div class="alerte-corps">
    {#if titre}<strong class="alerte-titre">{titre}</strong>{/if}
    <span>{@render children()}</span>
  </div>
  {#if action}<div class="alerte-action">{@render action()}</div>{/if}
</div>

<style>
  .v-alert { flex-wrap: wrap; }
  .alerte-icone { display: inline-flex; flex: none; margin-top: 1px; }
  .alerte-corps { display: flex; flex-direction: column; gap: 2px; flex: 1 1 min(140px, 100% - 30px); min-width: 0; }
  .alerte-titre { font-weight: 700; }
  .alerte-action { display: flex; align-items: center; flex: none; max-width: 100%; margin-left: auto; }
</style>
