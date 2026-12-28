<script lang="ts">
  import { ChoixPersonne, type PersonneProposee } from '@plbls/ui-svelte'
  import { notify } from '$plbls/lib/ui'
  import { enc, lire, nomPersonne, type CompteResume, type PageComptes } from '../../lib/acces.svelte'
  import Avatar from '../Avatar.svelte'

  type Ligne = PersonneProposee & { compte: CompteResume }
  let { label = 'Personne', exclus = [], onPick }: { label?: string; exclus?: string[]; onPick: (c: CompteResume) => void } = $props()
  let q = $state('')
  let trouves = $state.raw<CompteResume[] | null>(null)
  const gens = $derived((trouves ?? []).filter((c) => !exclus.includes(c.sub)).map((c): Ligne => ({ cle: c.sub, nom: nomPersonne(c), pseudo: c.pseudo, detail: c.email ?? undefined, mots: `${c.email ?? ''} ${c.sub}`, compte: c })))

  $effect(() => {
    const t = q.trim()
    let perime = false
    const h = setTimeout(() => lire<PageComptes>(`/accounts?q=${enc(t)}&limit=20`).then((p) => { if (!perime) trouves = p.accounts }, (e) => { if (!perime) notify.error(e, 'Recherche impossible') }), 200)
    return () => { perime = true; clearTimeout(h) }
  })
</script>

{#snippet photo(l: Ligne)}<Avatar nom={l.nom} userId={l.compte.user_id} taille="sm" />{/snippet}

<ChoixPersonne {label} placeholder="Nom, pseudo ou e-mail" {gens} {photo} filtrer={false} bind:recherche={q} introuvable={trouves ? 'Personne à ce nom.' : 'Recherche…'} vide={trouves ? 'Personne à ajouter.' : 'Recherche…'} onchoix={(l) => { q = ''; onPick(l.compte) }} />
