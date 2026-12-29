<script lang="ts">
  import { Attente, Bouton, confirmer, EtatVide, pluriel } from '@plbls/ui-svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { Lecture } from '$plbls/lib/lecture.svelte'
  import { notify } from '$plbls/lib/ui'
  import type { AdminOverview } from '$plbls/lib/types'
  import { api } from '../lib/api'
  import { router } from '../lib/route.svelte'

  const apercu = new Lecture(() => api.adminOverview())
  void apercu.lire()
  const q = $derived(router.parametre('q'))
  const liste = $derived((apercu.data?.servers ?? []).filter((s) => s.name.toLocaleLowerCase('fr').includes(q.trim().toLocaleLowerCase('fr'))))
  const quand = (d: string) => new Date(d).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })

  async function supprimer(s: AdminOverview['servers'][number]) {
    if (!(await confirmer({ titre: 'Supprimer le serveur', message: `Supprimer définitivement le serveur « ${s.name} » et tous ses messages ?`, action: 'Supprimer le serveur', destructif: true, saisie: { label: 'Saisis le nom du serveur pour confirmer', exiger: s.name } }))) return
    try { await api.adminDeleteServer(s.id); await apercu.lire() } catch (e) { notify.error(e, 'Le serveur n’a pas été supprimé') }
  }
  completerEntete(() => ({ recherche: { label: 'Rechercher un serveur', placeholder: 'Nom du serveur', valeur: q, oninput: (v: string) => router.regler({ q: v }) } }))
</script>

{#if !apercu.data}<Attente erreur={apercu.erreur} reessayer={apercu.lire} />
{:else if liste.length}
  <ul class="ad-carte">
    {#each liste as s (s.id)}
      <li class="ad-l">
        <span class="t"><b>{s.name}</b><small>{pluriel(s.members, 'membre')}, {pluriel(s.channels, 'salon')}, {pluriel(s.messages, 'message')}</small></span>
        <small>{s.last_message_at ? `Dernier message le ${quand(s.last_message_at)}` : 'Aucun message'}</small>
        <Bouton variante="discret" danger compact onclick={() => supprimer(s)} aria-label="Supprimer {s.name}">Supprimer</Bouton>
      </li>
    {/each}
  </ul>
{:else}<EtatVide icone="bulle">{q ? 'Aucun serveur ne correspond.' : 'Aucun serveur.'}</EtatVide>{/if}
