<script lang="ts" module>
  export interface CompteChoisi { id: string; pseudo: string; nom: string }
</script>

<script lang="ts">
  import { api } from '../lib/api'
  import { personnesProposees, type Destinataire } from '../lib/destinataires'
  import { app } from '../lib/store.svelte'
  import { notify } from '../../../socle/lib/ui'
  import ChoixDestinataire from './ChoixDestinataire.svelte'

  let { label, exclus = [], action, choix = $bindable([]), onchoix }: { label: string; exclus?: string[]; action?: string; choix?: string[]; onchoix?: (c: CompteChoisi) => void } = $props()

  let recherche = $state('')
  let trouves = $state.raw<Destinataire[]>([])
  const connus = $derived(personnesProposees(exclus).map((d) => ({ ...d, detail: undefined, groupe: undefined })))
  const gens = $derived([...connus, ...trouves.filter((t) => !exclus.includes(t.cle) && !connus.some((c) => c.cle === t.cle))])

  $effect(() => {
    const q = recherche.trim()
    if (!q) return
    let perime = false
    const t = setTimeout(() => api.adminUsers(q).then((l) => { if (!perime) trouves = l.map((u) => ({ cle: u.id, personne: u.id, nom: app.nomDe(u.id, u.pseudo), pseudo: u.pseudo })) }, (e) => { if (!perime) notify.error(e, 'Recherche de comptes impossible') }), 200)
    return () => { perime = true; clearTimeout(t) }
  })
</script>

<ChoixDestinataire {label} {gens} {action} bind:choix bind:recherche introuvable="Aucun compte à ce nom." onchoix={(d) => { if (action) recherche = ''; onchoix?.({ id: d.cle, pseudo: d.pseudo ?? d.nom, nom: d.nom }) }} />
