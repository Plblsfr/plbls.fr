<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import Ciel from './connexion/Ciel.svelte'
  import LiensLegaux from '../components/LiensLegaux.svelte'
  import { loginUrl, registerUrl } from '../lib/auth'
  import { app } from '../lib/store.svelte'
  import { platform } from '../lib/platform'
  import { messageOf, notify } from '../lib/ui'
  import { hrefs, router } from '../lib/route.svelte'
  import { ESPACE_IA } from '../sections/ia/ia'

  const auth = platform.auth
  const Downloads = platform.slots.login
  let busy = $state(false)
  let tour = 0

  async function signIn(register: boolean) {
    const mien = ++tour
    busy = true
    try {
      await auth!.login(register)
      await app.boot()
      if (app.phase === 'login') notify.fail(`Connexion refusée par le serveur : ${await auth!.diagnose()}`)
    } catch (e) {
      if (mien !== tour) return
      // Tauri rejette avec une simple chaîne : on l'affiche telle quelle plutôt que le message générique
      notify.fail(typeof e === 'string' && e ? e : e instanceof Error && e.message ? e.message : messageOf(e, 'Connexion impossible'))
    } finally {
      if (mien === tour) busy = false
    }
  }
  function annuler() {
    tour++
    busy = false
  }
</script>

<div class="connexion">
  <Ciel />

  <section class="entree" aria-labelledby="entree-titre">
    <div class="pile">
      <div class="tete">
        <h2 id="entree-titre">Connexion</h2>
        <p class="v-mute">Un seul compte plbls.fr pour Estompe et les autres services.</p>
      </div>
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
        <div class="applis">
          <span class="v-eyebrow">Applications</span>
          <Downloads />
        </div>
      {/if}
      <div class="legal">
        <p class="v-note">En continuant, tu acceptes les conditions d’utilisation.</p>
        <LiensLegaux />
      </div>
    </div>
  </section>
</div>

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
  .applis { display: flex; flex-direction: column; gap: 10px; }
  .legal { display: flex; flex-direction: column; gap: 4px; }
  .legal p { margin: 0; }
  @media (max-width: 900px) {
    .connexion { flex-direction: column; flex-wrap: nowrap; }
    .entree { flex: 1 0 auto; align-items: flex-start; padding: 32px 16px 40px; }
  }
  @media (pointer: coarse) {
    .actions :global(.plbls-button) { min-height: 44px; }
  }
</style>
