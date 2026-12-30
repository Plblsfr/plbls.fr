<script lang="ts">
  import { Alerte, Attente, Bouton, Icon } from '@plbls/ui-svelte'
  import CarteInvitation from '../../../apps/estompe/components/CarteInvitation.svelte'
  import ChampPseudo from '../components/ChampPseudo.svelte'
  import DemandeAcces from '../components/DemandeAcces.svelte'
  import { api, ApiError } from '../../../apps/estompe/lib/api'
  import { codeInvitation, LIEN_MORT } from '../../../apps/estompe/lib/arrivee'
  import { logout } from '../../../socle/lib/auth'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import type { LienInvitation } from '../../../apps/estompe/lib/types'
  import { estPanne, messageOf, notify } from '../../../socle/lib/ui'

  let { code }: { code: string } = $props()
  const nouveau = $derived(app.phase !== 'ready')
  const sansAcces = $derived(nouveau && app.phase !== 'activate')
  let lien = $state.raw<LienInvitation | null>(null)
  let mort = $state(false)
  let erreur = $state('')
  let occupe = $state(false)
  let demande = $state(false)
  let autre = $state('')
  let pseudo = $state(app.pseudoPropose)
  let refuse = $state('')
  let champ = $state<ChampPseudo>()
  let saisie = $state<HTMLInputElement>()
  $effect(() => saisie?.focus())

  async function lire() {
    mort = false
    erreur = ''
    try {
      const l = await api.invite(code)
      if (l.server_id && !nouveau && app.servers.some((s) => s.id === l.server_id)) return router.remplacer(hrefs.channel(l.server_id))
      demande = sansAcces && !l.opens_access
      lien = l
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) mort = true
      else erreur = estPanne(e) ? 'Ton invitation est gardée. Elle s\'ouvre dès que Plbls répond.' : messageOf(e, 'Impossible de lire cette invitation pour le moment.')
    }
  }
  void lire()

  async function rejoindre(e: Event) {
    e.preventDefault()
    const choisi = champ?.verifier()
    if (choisi === '') return
    occupe = true
    erreur = ''
    try {
      if (choisi) {
        if (sansAcces) await api.enterByInvite(code)
        await api.activate(choisi).catch((err) => { if (!(err instanceof ApiError && err.code === 'already_activated')) throw err })
      }
      const s = await api.joinServer(code)
      router.remplacer(hrefs.channel(s.id))
      if (nouveau) await app.boot()
      else await app.refreshServers()
      notify.ok(`Tu as rejoint « ${s.name} »`)
    } catch (err) {
      const refus = err instanceof ApiError ? err.code : ''
      if (refus === 'access_required') demande = true
      else if (refus === 'invalid_code') mort = true
      else if (refus.includes('pseudo')) refuse = messageOf(err)
      else erreur = messageOf(err, 'Tu n\'as pas pu rejoindre ce serveur. Réessaie dans un instant.')
    } finally {
      occupe = false
    }
  }
</script>

<svelte:element this={nouveau ? 'main' : 'div'} class="acces">
  {#if mort}
    <div class="acces-carte">
      <span class="acces-pastille" aria-hidden="true"><Icon name="lien" size={22} /></span>
      <h1>Invitation</h1>
      <Alerte ton="danger">{LIEN_MORT}</Alerte>
      <form class="autre" onsubmit={(e) => { e.preventDefault(); if (autre.trim()) router.go(hrefs.join(codeInvitation(autre))) }}>
        <label class="plbls-field__label" for="autre-lien">Tu as un autre lien ou un code ?</label>
        <div class="autre-ligne">
          <input id="autre-lien" class="plbls-input v-mono" bind:this={saisie} bind:value={autre} placeholder="ABCDE-23456" autocomplete="off" required />
          <Bouton type="submit" disabled={!autre.trim()}>Rejoindre</Bouton>
        </div>
      </form>
      <a class="plbls-button plbls-button--contour plbls-button--block" href={hrefs.home()}>{nouveau ? 'Continuer sans invitation' : 'Retour à l\'accueil'}</a>
    </div>
  {:else if lien && demande}
    <div class="acces-carte">
      <CarteInvitation {code} {lien} />
      <p class="acces-texte">Pour rejoindre {lien.name}, il te faut d'abord l'accès à Plbls. Ton invitation reste valable.</p>
      <DemandeAcces onouvert={() => app.boot()} />
      <Bouton variante="lien" class="acces-second" onclick={() => logout()}>Se déconnecter</Bouton>
    </div>
  {:else if lien}
    <form class="acces-carte" novalidate onsubmit={rejoindre}>
      <h1 class="v-sr">Rejoindre {lien.name}</h1>
      <CarteInvitation {code} {lien} />
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      {#if nouveau}<ChampPseudo bind:this={champ} bind:pseudo bind:refuse />{/if}
      <Bouton type="submit" bloc {occupe}>Rejoindre {lien.name}</Bouton>
      {#if nouveau}<Bouton variante="lien" class="acces-second" onclick={() => logout()}>Se déconnecter</Bouton>
      {:else}<a class="plbls-button plbls-button--lien acces-second" href={hrefs.home()}>Pas maintenant</a>{/if}
    </form>
  {:else}
    <div class="acces-attente"><Attente titre="Plbls ne répond pas" {erreur} reessayer={lire} texte="Lecture de l'invitation…" /></div>
  {/if}
</svelte:element>

<style>
  .autre { display: flex; flex-direction: column; gap: 6px; }
  .autre-ligne { display: flex; gap: 8px; }
  .autre input { flex: 1; min-width: 0; }
</style>
