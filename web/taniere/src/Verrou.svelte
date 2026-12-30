<script lang="ts">
  import { Alerte, Attente, Bouton } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { messageOf } from '$socle/lib/ui'
  import Logo from './components/Logo.svelte'
  import { ApiError } from './lib/api'
  import { seDeconnecter, type Refus } from './lib/porte'
  import { clePossible, demanderDefi, ouvrirParCle, ouvrirParCode, type Defi } from './lib/verrou'

  let { refus, onouvert }: { refus: Refus; onouvert: () => Promise<void> } = $props()
  let defi = $state.raw<Defi | null>(null)
  let illisible = $state('')
  let erreur = $state('')
  let occupe = $state<'' | 'cle' | 'code'>('')
  let motDePasse = $state('')
  let otp = $state('')
  const parCle = $derived(!!defi && clePossible(defi))

  async function lire() {
    illisible = ''
    try { defi = await demanderDefi() } catch (e) { illisible = messageOf(e, 'Tanière ne répond pas pour le moment.') }
  }
  async function ouvrir(moyen: 'cle' | 'code') {
    if (occupe) return
    occupe = moyen
    erreur = ''
    try {
      await (moyen === 'cle' ? ouvrirParCle() : ouvrirParCode(motDePasse, otp))
      await onouvert()
    } catch (e) {
      otp = ''
      erreur = e instanceof ApiError ? e.message : e instanceof DOMException && e.name === 'NotAllowedError' ? 'Le déverrouillage a été annulé. Tu peux réessayer.' : 'Cet appareil n’a pas pu utiliser la clé d’accès.'
    } finally { occupe = '' }
  }
  onMount(() => void lire())
</script>

<main class="ad-seul">
  <div class="ad-porte">
    <Logo taille={84} />
    <h1 class="ad-phrase">Tanière est verrouillée</h1>
    {#if !defi}<Attente texte="Lecture de tes moyens de connexion…" erreur={illisible} reessayer={lire} />
    {:else}
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      {#if parCle}
        <p>Déverrouille avec ta clé d'accès : ton empreinte, ton visage ou le code PIN de cet appareil.</p>
        <Bouton icone="cadenas" occupe={occupe === 'cle'} onclick={() => ouvrir('cle')}>Déverrouiller</Bouton>
      {/if}
      {#if defi.otp}
        <form class="ad-code" onsubmit={(e) => { e.preventDefault(); void ouvrir('code') }}>
          <p>{parCle ? 'Ou avec ton mot de passe et le code de ton téléphone.' : 'Déverrouille avec ton mot de passe et le code de ton téléphone.'}</p>
          <input type="text" name="username" autocomplete="username" value={refus.nom} hidden readonly />
          <div class="plbls-field">
            <label class="plbls-field__label" for="ver-mdp">Mot de passe</label>
            <input id="ver-mdp" class="plbls-input" type="password" bind:value={motDePasse} autocomplete="current-password" required />
          </div>
          <div class="plbls-field">
            <label class="plbls-field__label" for="ver-otp">Code de double authentification</label>
            <input id="ver-otp" class="plbls-input" bind:value={otp} inputmode="numeric" autocomplete="one-time-code" required />
          </div>
          <Bouton type="submit" variante={parCle ? 'contour' : 'plein'} occupe={occupe === 'code'}>Déverrouiller avec le code</Bouton>
        </form>
      {:else if !parCle}
        <p>Ta clé d'accès ne marche pas dans ce navigateur. Active la double authentification dans Plbls, puis reviens ici.</p>
      {/if}
      <details>
        <summary>Téléphone ou clé d'accès perdus ?</summary>
        <p>Déconnecte-toi, puis reconnecte-toi à Plbls avec un code de secours. Dans les dix minutes, ouvre <a href="{refus.plbls}/#/parametres/account">ton compte</a>, retire la double authentification et active-la sur ton nouveau téléphone.</p>
      </details>
    {/if}
    <Bouton variante="discret" compact onclick={() => seDeconnecter(refus.gateway, refus.plbls)}>Se déconnecter</Bouton>
  </div>
</main>
