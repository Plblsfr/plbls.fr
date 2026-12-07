<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'

  type Props = {
    ton?: 'neutre' | 'ok' | 'attention' | 'danger' | 'info' | 'rose' | 'encre'
    icone?: IconName
    titre?: string
    class?: string
    children: Snippet
  }

  const CLASSES = { neutre: '', ok: 'ok', attention: 'att', danger: 'dgr', info: 'info', rose: 'rose', encre: 'encre' }

  let { ton = 'neutre', icone, titre, class: classe = '', children }: Props = $props()
</script>

<span class="v-tag {CLASSES[ton]} {classe}" title={titre}>{#if icone}<Icon name={icone} size={12} />{/if}{@render children()}</span>
