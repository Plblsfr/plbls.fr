<script lang="ts">
  import { api } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../lib/ui'
  import Icon from '../../components/Icon.svelte'
  import type { Voyage } from './api'
  import CarteVoyage from './CarteVoyage.svelte'
  import { contenuPartage } from './lien'

  let { voyage, onsent }: { voyage: Voyage; onsent?: () => void } = $props()

  interface Cible { cle: string; nom: string; detail: string; envoyer: (contenu: string) => Promise<unknown> }

  let filtre = $state('')
  let choisie = $state('')
  let message = $state('')
  let envoi = $state(false)

  $effect(() => {
    for (const s of app.servers) if (!app.details[s.id]) void app.loadServer(s.id).catch(() => {})
  })

  const cibles = $derived.by((): Cible[] => {
    const dms = app.dms.map((d) => ({ cle: `d:${d.id}`, nom: d.other.pseudo, detail: 'Message privé', envoyer: (c: string) => api.sendDMMessage(d.id, c) }))
    const salons = app.servers.flatMap((s) => (app.details[s.id]?.channels ?? [])
      .filter((c) => c.kind === 'text' && !c.locked && (!c.permissions || c.permissions.includes('send_messages')))
      .map((c) => ({ cle: `c:${c.id}`, nom: `#${c.name}`, detail: `${s.name} · salon`, envoyer: (contenu: string) => api.sendChannelMessage(c.id, contenu) })))
    const q = filtre.trim().toLowerCase()
    return [...dms, ...salons].filter((c) => !q || `${c.nom} ${c.detail}`.toLowerCase().includes(q))
  })

  const calcul = $derived(voyage.calcul)

  async function envoyer(e: SubmitEvent) {
    e.preventDefault()
    const c = cibles.find((x) => x.cle === choisie)
    if (!c || !calcul) return
    envoi = true
    try {
      await c.envoyer(contenuPartage({ id: voyage.id, titre: voyage.titre, jours: calcul.jours.length, distance_m: calcul.totaux.distance_m }, message))
      notify.ok(`Voyage envoyé à ${c.nom}.`)
      onsent?.()
    } catch (err) {
      notify.error(err, 'Le voyage n’a pas pu être envoyé')
    } finally {
      envoi = false
    }
  }
</script>

{#if !calcul}
  <p class="v-note">Calculez l’itinéraire avant de le partager : la card affiche les étapes, la distance et les coûts.</p>
{:else}
  <div class="voy-envoi">
    <form class="voy-envoi-form" onsubmit={envoyer}>
      <p class="v-note">Les destinataires voient le voyage en lecture seule, tel qu’il est au moment où ils l’ouvrent.</p>
      <label class="voy-envoi-filtre">
        <Icon name="cherche" size={16} />
        <span class="v-sr">Chercher une conversation</span>
        <input class="plbls-input" type="search" placeholder="Une personne, un salon…" maxlength="60" bind:value={filtre} />
      </label>
      {#if !cibles.length}
        <p class="v-note">{filtre ? 'Aucune conversation ne correspond.' : 'Aucune conversation pour l’instant.'}</p>
      {:else}
        <fieldset class="voy-envoi-liste">
          <legend class="v-sr">Destinataire</legend>
          {#each cibles as c (c.cle)}
            <label class="voy-envoi-cible">
              <span class="voy-initiale" aria-hidden="true">{c.nom.replace('#', '').charAt(0).toUpperCase()}</span>
              <span class="voy-envoi-texte"><b class="truncate">{c.nom}</b><span class="voy-lab truncate">{c.detail}</span></span>
              <input type="radio" name="voy-dest" value={c.cle} bind:group={choisie} />
            </label>
          {/each}
        </fieldset>
      {/if}
      <label class="voy-champ">Message<input class="plbls-input" maxlength="500" placeholder="Voilà le plan pour samedi" bind:value={message} /></label>
      <button class="plbls-button" type="submit" disabled={!choisie || envoi}>{envoi ? 'Envoi…' : 'Envoyer'}</button>
    </form>
    <div class="voy-envoi-apercu">
      <span class="voy-lab">Aperçu</span>
      <CarteVoyage {voyage} />
    </div>
  </div>
{/if}
