<script lang="ts">
  import { app } from '../lib/store.svelte'
  import Avatar from './Avatar.svelte'

  let { sub = '', nom }: { sub?: string | null; nom: string } = $props()
  const affiche = $derived(app.nomDuCompte(sub, nom))
</script>

<span class="ad-qui"><Avatar nom={affiche} userId={app.duCompte(sub)?.id} taille="sm" /><span class="v-ell">{affiche}</span></span>
