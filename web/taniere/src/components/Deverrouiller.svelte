<script lang="ts">
  import { Alerte, Attente, Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { messageOf } from '$socle/lib/ui'
  import { ApiError } from '../lib/api'
  import { ajouterCeTelephone, appareilIci, dansLAppli, ouvrirParEmpreinte } from '../lib/appli'
  import { clePossible, demanderDefi, ouvrirParCle, ouvrirParCode, type Defi } from '../lib/verrou'

  let { nom, empreinte = false, confirmation = false, onouvert }: { nom: string; empreinte?: boolean; confirmation?: boolean; onouvert: () => void | Promise<void> } = $props()
  const verbe = $derived(confirmation ? 'Confirme' : 'Déverrouille')
  const bouton = $derived(confirmation ? 'Confirmer' : 'Déverrouiller')
  const annule = $derived(confirmation ? 'La confirmation a été annulée. Tu peux réessayer.' : 'Le déverrouillage a été annulé. Tu peux réessayer.')
  let defi = $state.raw<Defi | null>(null)
  let illisible = $state('')
  let erreur = $state('')
  let occupe = $state<'' | 'cle' | 'code' | 'empreinte'>('')
  let connu = $state(dansLAppli() && !!appareilIci())
  let retenir = $state(true)
  let motDePasse = $state('')
  let otp = $state('')
  const parCle = $derived(!!defi && clePossible(defi))

  async function lire() {
    illisible = ''
    try { defi = await demanderDefi() } catch (e) { illisible = messageOf(e, 'Tanière ne répond pas pour le moment.') }
  }
  async function ouvrir(moyen: 'cle' | 'code' | 'empreinte') {
    if (occupe) return
    occupe = moyen
    erreur = ''
    try {
      if (moyen === 'empreinte' && !(await ouvrirParEmpreinte())) {
        erreur = appareilIci() ? annule : 'Ce téléphone n’est plus enregistré. Déverrouille avec le code pour l’ajouter de nouveau.'
        return
      }
      if (moyen === 'cle') await ouvrirParCle()
      if (moyen === 'code') {
        await ouvrirParCode(motDePasse, otp)
        if (dansLAppli() && !connu && retenir) await ajouterCeTelephone().catch(() => {})
      }
      await onouvert()
    } catch (e) {
      otp = ''
      erreur = e instanceof ApiError ? e.message : e instanceof DOMException && e.name === 'NotAllowedError' ? annule : 'Cet appareil n’a pas pu utiliser la clé d’accès.'
    } finally { occupe = ''; connu = dansLAppli() && !!appareilIci() }
  }
  onMount(() => { void lire(); if (empreinte && connu) void ouvrir('empreinte') })
</script>

{#if connu}
  <p>{verbe} avec ton empreinte, ou le code de ce téléphone.</p>
  <Bouton icone="cadenas" occupe={occupe === 'empreinte'} onclick={() => ouvrir('empreinte')}>{bouton}</Bouton>
{/if}
{#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
{#if !defi}<Attente texte="Lecture de tes moyens de connexion…" erreur={illisible} reessayer={lire} />
{:else}
  {#if parCle}
    <p>{verbe} avec ta clé d'accès : ton empreinte, ton visage ou le code PIN de cet appareil.</p>
    <Bouton icone="cadenas" occupe={occupe === 'cle'} onclick={() => ouvrir('cle')}>{bouton}</Bouton>
  {/if}
  {#if defi.otp}
    <form class="ad-code" onsubmit={(e) => { e.preventDefault(); void ouvrir('code') }}>
      <p>{connu ? 'Ou avec ton mot de passe et ton code de double authentification.' : parCle ? 'Ou avec ton mot de passe et le code de ton téléphone.' : `${verbe} avec ton mot de passe et le code de ton téléphone.`}</p>
      <input type="text" name="username" autocomplete="username" value={nom} hidden readonly />
      <div class="plbls-field">
        <label class="plbls-field__label" for="ver-mdp">Mot de passe</label>
        <input id="ver-mdp" class="plbls-input" type="password" bind:value={motDePasse} autocomplete="current-password" required />
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ver-otp">Code de double authentification</label>
        <input id="ver-otp" class="plbls-input" bind:value={otp} inputmode="numeric" autocomplete="one-time-code" required />
      </div>
      {#if dansLAppli() && !connu}<Interrupteur bind:checked={retenir}>Ouvrir avec l’empreinte la prochaine fois</Interrupteur>{/if}
      <Bouton type="submit" variante={parCle || connu ? 'contour' : 'plein'} occupe={occupe === 'code'}>{bouton} avec le code</Bouton>
    </form>
  {:else if !parCle && !connu}
    <p>Ta clé d'accès ne marche pas dans ce navigateur. Active la double authentification dans Plbls, puis reviens ici.</p>
  {/if}
{/if}
