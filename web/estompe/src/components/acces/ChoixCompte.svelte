<script lang="ts">
  import { notify } from '../../lib/ui'
  import { app } from '../../lib/store.svelte'
  import { enc, lire, type Compte, type PageComptes } from '../../lib/acces.svelte'
  import type { Destinataire } from '../../lib/destinataires'
  import ChoixDestinataire from '../ChoixDestinataire.svelte'

  let { id, label = 'Compte', onPick, placeholder = 'Nom, pseudo ou e-mail' }: { id: string; label?: string; onPick: (c: Compte) => void; placeholder?: string } = $props()
  let q = $state('')
  let trouves = $state.raw<PageComptes | null>(null)

  const ligne = (c: Compte): Destinataire & { source: Compte } => {
    const p = app.duCompte(c.sub)
    return { cle: c.sub, personne: p?.id, source: c, nom: app.nomDuCompte(c.sub, c.display_name || c.email || c.sub), pseudo: p?.pseudo, detail: c.email ?? undefined, mots: `${c.email ?? ''} ${c.display_name ?? ''} ${c.sub}` }
  }
  const connus = $derived(app.gens.filter((p) => p.sub).map((p) => ligne({ sub: p.sub!, email: null, display_name: p.nom, last_seen_at: null, in_keycloak: true })))
  const gens = $derived([...(trouves?.accounts ?? []).map(ligne), ...connus.filter((c) => !trouves?.accounts.some((t) => t.sub === c.cle))])

  $effect(() => {
    const t = q.trim()
    trouves = null
    if (t.length < 2) return
    let perime = false
    const h = setTimeout(() => lire<PageComptes>(`/accounts?q=${enc(t)}&limit=8`).then((p) => { if (!perime) trouves = p }, (e) => { if (!perime) notify.error(e, 'Recherche de comptes impossible') }), 250)
    return () => { perime = true; clearTimeout(h) }
  })
</script>

<ChoixDestinataire {id} {label} {placeholder} {gens} bind:recherche={q} vide="Écris un nom, un pseudo ou une adresse e-mail." introuvable={q.trim().length < 2 || trouves ? 'Aucun compte à ce nom.' : 'Recherche…'} onchoix={(d) => { q = ''; onPick((d as ReturnType<typeof ligne>).source) }} />
