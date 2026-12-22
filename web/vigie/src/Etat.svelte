<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { ETATS, type Etat } from './lib'

  let { etat }: { etat: Etat } = $props()
</script>

<span class="etat {etat}"><Icon name={ETATS[etat].icone} size={16} />{ETATS[etat].label}</span>
