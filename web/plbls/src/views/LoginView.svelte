<script lang="ts">
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import Ciel from './connexion/Ciel.svelte'
  import LiensLegaux from '../../../socle/components/LiensLegaux.svelte'
  import { loginUrl, registerUrl } from '../../../socle/lib/auth'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { platform } from '../../../socle/lib/platform'
  import CarteInvitation from '../../../apps/estompe/components/CarteInvitation.svelte'
  import { api, ApiError } from '../../../apps/estompe/lib/api'
  import { LIEN_MORT } from '../../../apps/estompe/lib/arrivee'
  import { debug } from '../../../socle/lib/debuglog.svelte'
  import type { LienInvitation } from '../../../apps/estompe/lib/types'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import { ESPACE_IA } from '../../../apps/ia/ia'

  const auth = platform.auth
  const Downloads = platform.slots.login
  let busy = $state(false)
  let echec = $state(false)
  const code = $derived(router.current.name === 'join' ? router.current.code : '')
  let lien = $state.raw<LienInvitation | null>(null)
  let mort = $state(false)
  $effect(() => {
    const c = code
    lien = null
    mort = false
    if (c) api.invite(c).then((l) => { if (c === code) lien = l }, (e) => { if (c === code) mort = e instanceof ApiError && e.status === 404 })
  })
  let tour = 0

  async function signIn(register: boolean) {
    const mien = ++tour
    busy = true
    echec = false
    try {
      await auth!.login(register)
      await app.boot()
      if (app.phase === 'login') { echec = true; debug.log('error', 'connexion', await auth!.diagnose()) }
    } catch (e) {
      if (mien !== tour) return
      echec = true
      debug.log('error', 'connexion', String(e))
    } finally {
      if (mien === tour) busy = false
    }
  }
  function annuler() {
    tour++
    busy = false
  }
</script>

<main class="connexion">
  <Ciel {lien} />

  <section class="entree" aria-labelledby="entree-titre">
    <div class="pile">
      <div class="tete">
        <h2 id="entree-titre">Connexion</h2>
        <p class="v-mute">{lien ? `Connecte-toi pour rejoindre ${lien.name}.` : 'Un seul compte pour les messages, les films, les photos et le reste.'}</p>
      </div>
      {#if lien}<CarteInvitation {code} {lien} />{/if}
      {#if mort}<Alerte ton="attention">{LIEN_MORT}</Alerte>{/if}
      {#if app.sessionPerdue}<Alerte>Ta session a expiré. Reconnecte-toi pour continuer.</Alerte>{/if}
      {#if echec}<Alerte ton="danger">La connexion n'a pas abouti. Réessaie, ou préviens la personne qui t'a invité.</Alerte>{/if}
      <div class="actions">
        {#if auth}
          <button class="plbls-button plbls-button--block" class:is-busy={busy} disabled={busy} onclick={() => signIn(false)}>Se connecter</button>
          <Bouton variante="contour" bloc disabled={busy} onclick={() => signIn(true)}>Créer un compte</Bouton>
        {:else}
          <a class="plbls-button plbls-button--block" href={loginUrl()}>Se connecter</a>
          <a class="plbls-button plbls-button--contour plbls-button--block" href={registerUrl()}>Créer un compte</a>
        {/if}
      </div>
      {#if platform.ia}<Bouton variante="discret" bloc icone="ia" onclick={() => router.go(hrefs.space(ESPACE_IA))}>IA locale, sans compte</Bouton>{/if}
      {#if busy}
        <div class="v-well attente" role="status">
          <span class="v-wave" aria-hidden="true"><i style="height: 8px"></i><i style="height: 16px"></i><i style="height: 11px"></i></span>
          <span class="attente-texte"><b>En attente du navigateur</b><span class="v-note">Termine la connexion dans ton navigateur, puis reviens ici.</span><Bouton variante="contour" compact onclick={annuler}>Annuler</Bouton></span>
        </div>
      {/if}
      {#if Downloads}
        <Downloads />
      {/if}
      <div class="legal">
        <p class="v-note">En continuant, tu acceptes les conditions d’utilisation.</p>
        <LiensLegaux />
      </div>
    </div>
  </section>
</main>

<style>
  .connexion { height: 100%; display: flex; flex-wrap: wrap; background: var(--papier); overflow: auto; }
  .entree { flex: 1 1 440px; min-width: 0; display: flex; align-items: center; justify-content: center; padding: 56px 32px; }
  .pile { width: 100%; max-width: 360px; display: flex; flex-direction: column; gap: 24px; }
  .tete { display: flex; flex-direction: column; gap: 8px; }
  .tete h2 { margin: 0; font-family: var(--f-titre); font-size: 32px; font-weight: 700; letter-spacing: -0.04em; line-height: 1.1; }
  .tete p { margin: 0; }
  .actions { display: flex; flex-direction: column; gap: 10px; }
  .actions :global(.plbls-button) { border-radius: var(--r-p); text-decoration: none; }
  .actions :global(.plbls-button:not(.plbls-button--contour)) { background: var(--rose-texte); border-color: var(--rose-texte); color: var(--papier); }
  .actions :global(.plbls-button:not(.plbls-button--contour):hover:not(:disabled)) { background: var(--encre); border-color: var(--encre); }
  .attente { display: flex; align-items: flex-start; gap: 12px; }
  .attente .v-wave { height: 18px; padding-top: 2px; }
  .attente-texte { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; font-size: 14px; }
  .legal { display: flex; flex-direction: column; gap: 4px; }
  .legal p { margin: 0; }
  @media (max-width: 900px) {
    .connexion { flex-direction: column; flex-wrap: nowrap; }
    .entree { flex: 1 0 auto; align-items: flex-start; padding: 32px 16px 40px; }
  }
</style>
