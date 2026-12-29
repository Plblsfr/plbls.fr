<script lang="ts" module>
  import type { PersonneProposee } from '@plbls/ui-svelte'
  export interface GensProposes extends PersonneProposee { pseudo: string }
</script>
<script lang="ts">
  import { ChoixPersonne } from '@plbls/ui-svelte'
  import { notify } from '$plbls/lib/ui'
  import type { AdminUser } from '$plbls/lib/types'
  import { api } from '../lib/api'
  import { app } from '../lib/store.svelte'
  import Avatar from './Avatar.svelte'

  let { label, exclus = [], action, choix = $bindable([]), onchoix }: { label: string; exclus?: string[]; action?: string; choix?: string[]; onchoix?: (p: GensProposes) => void } = $props()

  let recherche = $state('')
  let trouves = $state.raw<AdminUser[]>([])
  const gens = $derived([...app.gens, ...trouves.filter((t) => !app.gens.some((g) => g.id === t.id))].filter((g) => !exclus.includes(g.id)).map((g): GensProposes => ({ cle: g.id, nom: g.name || g.pseudo, pseudo: g.pseudo })))

  $effect(() => {
    const q = recherche.trim()
    if (!q) return
    let perime = false
    const t = setTimeout(() => api.adminUsers(q).then((l) => { if (!perime) trouves = l }, (e) => { if (!perime) notify.error(e, 'Recherche de comptes impossible') }), 200)
    return () => { perime = true; clearTimeout(t) }
  })
</script>

{#snippet photo(p: GensProposes)}<Avatar nom={p.nom} userId={p.cle} taille="sm" />{/snippet}

<ChoixPersonne {label} {gens} {action} {photo} bind:choix bind:recherche introuvable="Aucun compte à ce nom." onchoix={(p) => { if (action) recherche = ''; onchoix?.(p) }} />
