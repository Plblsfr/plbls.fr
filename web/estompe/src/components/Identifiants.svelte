<script lang="ts">
  import { Alerte, Attente, Bouton, Interrupteur, Modal } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { ApiError, requestAt } from '../lib/api'
  import { config } from '../lib/config'
  import { Lecture } from '../lib/lecture.svelte'
  import { messageOf, notify } from '../lib/ui'

  interface Compte { email: string; email_editable: boolean; otp: boolean }

  let { nom }: { nom: string } = $props()

  const compte = new Lecture(() => requestAt<Compte>(config.gatewayUrl, 'GET', '/auth/account'), 'Ton adresse e-mail n’a pas pu être lue.')
  onMount(() => void compte.lire())

  let ouvert = $state<'' | 'mdp' | 'email' | 'code'>('')
  let occupe = $state(false)
  let erreur = $state('')
  let actuel = $state('')
  let otp = $state('')
  let nouveau = $state('')
  let email = $state('')
  let code = $state('')
  let montrer = $state(false)
  const type = $derived(montrer ? 'text' : 'password')

  function ouvrir(quoi: 'mdp' | 'email') {
    fermer()
    ouvert = quoi
  }
  function fermer() {
    ouvert = ''
    erreur = actuel = otp = nouveau = email = code = ''
    montrer = false
  }
  const appeler = <T,>(chemin: string, corps: unknown) => requestAt<T>(config.gatewayUrl, 'POST', `/auth/account/${chemin}`, corps)

  async function envoyer(e: SubmitEvent, action: () => Promise<void>) {
    e.preventDefault()
    if (occupe) return
    occupe = true
    erreur = ''
    try { await action() } catch (x) { erreur = x instanceof ApiError && !x.code.startsWith('http_') ? x.message : messageOf(x, 'Le changement n’a pas pu être fait.') } finally { occupe = false }
  }
  async function changerMotDePasse() {
    const r = await appeler<{ other_sessions_closed: boolean }>('password', { current_password: actuel, new_password: nouveau, otp })
    fermer()
    if (r.other_sessions_closed) notify.ok('Mot de passe changé. Tes autres appareils sont déconnectés.')
    else notify.fail('Mot de passe changé, mais tes autres appareils n’ont pas pu être déconnectés.')
  }
  async function demanderCode() {
    await appeler('email', { current_password: actuel, email, otp })
    actuel = otp = ''
    ouvert = 'code'
  }
  async function confirmer() {
    const r = await appeler<{ email: string }>('email/confirm', { code })
    if (compte.data) compte.data = { ...compte.data, email: r.email }
    fermer()
    notify.ok('Adresse e-mail changée')
  }
</script>

{#if compte.data}
  <div class="p-ligne">
    <span class="p-grow"><span class="p-nom">Adresse e-mail : {compte.data.email || 'aucune'}</span>{#if !compte.data.email_editable}<span class="v-note">Pour changer d’adresse, demande à l’administrateur.</span>{/if}</span>
    {#if compte.data.email_editable}<Bouton variante="contour" compact aria-label="Changer mon adresse e-mail" onclick={() => ouvrir('email')}>Changer</Bouton>{/if}
  </div>
  <div class="p-ligne">
    <span class="p-grow"><span class="p-nom">Mot de passe</span></span>
    <Bouton variante="contour" compact aria-label="Changer mon mot de passe" onclick={() => ouvrir('mdp')}>Changer</Bouton>
  </div>
{:else}
  <div class="p-ligne"><Attente texte="Lecture de ton compte…" erreur={compte.erreur} reessayer={compte.lire} /></div>
{/if}
{#if config.keycloakIssuer}
  <div class="p-ligne">
    <span class="p-grow"><span class="p-nom">Clés d’accès et double authentification</span><span class="v-note">Elles se règlent sur la page de connexion, dans un nouvel onglet.</span></span>
    <a class="plbls-button plbls-button--compact plbls-button--contour" href="{config.keycloakIssuer}/account/account-security/signing-in" target="_blank" rel="noopener noreferrer">Ouvrir</a>
  </div>
{/if}

{#snippet preuve()}
  <div class="plbls-field">
    <label class="plbls-field__label" for="id-actuel">Mot de passe actuel</label>
    <input id="id-actuel" class="plbls-input" {type} bind:value={actuel} autocomplete="current-password" autocapitalize="none" spellcheck="false" required />
  </div>
  {#if compte.data?.otp}
    <div class="plbls-field">
      <label class="plbls-field__label" for="id-otp">Code de double authentification</label>
      <input id="id-otp" class="plbls-input" bind:value={otp} inputmode="numeric" autocomplete="one-time-code" required />
    </div>
  {/if}
{/snippet}

{#if ouvert === 'mdp'}
  <Modal title="Changer mon mot de passe" onclose={fermer}>
    <form class="idt" onsubmit={(e) => envoyer(e, changerMotDePasse)}>
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      <input type="text" name="username" autocomplete="username" value={compte.data?.email || nom} hidden readonly />
      {@render preuve()}
      <div class="plbls-field">
        <label class="plbls-field__label" for="id-nouveau">Nouveau mot de passe</label>
        <input id="id-nouveau" class="plbls-input" {type} bind:value={nouveau} autocomplete="new-password" autocapitalize="none" spellcheck="false" minlength="8" maxlength="128" aria-describedby="id-nouveau-aide" required />
        <span class="plbls-field__aide" id="id-nouveau-aide">Au moins 8 caractères. Tes autres appareils seront déconnectés.</span>
      </div>
      <Interrupteur bind:checked={montrer}>Afficher les mots de passe</Interrupteur>
      <div class="v-actions">
        <Bouton variante="contour" onclick={fermer}>Annuler</Bouton>
        <Bouton type="submit" {occupe}>Changer le mot de passe</Bouton>
      </div>
    </form>
  </Modal>
{:else if ouvert === 'email'}
  <Modal title="Changer mon adresse e-mail" onclose={fermer}>
    <form class="idt" onsubmit={(e) => envoyer(e, demanderCode)}>
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      <div class="plbls-field">
        <label class="plbls-field__label" for="id-email">Nouvelle adresse e-mail</label>
        <input id="id-email" class="plbls-input" type="email" bind:value={email} autocomplete="email" spellcheck="false" maxlength="254" aria-describedby="id-email-aide" required />
        <span class="plbls-field__aide" id="id-email-aide">Un code y sera envoyé pour vérifier qu’elle est bien à toi.</span>
      </div>
      {@render preuve()}
      <Interrupteur bind:checked={montrer}>Afficher le mot de passe</Interrupteur>
      <div class="v-actions">
        <Bouton variante="contour" onclick={fermer}>Annuler</Bouton>
        <Bouton type="submit" {occupe}>Recevoir le code</Bouton>
      </div>
    </form>
  </Modal>
{:else if ouvert === 'code'}
  <Modal title="Confirmer mon adresse e-mail" onclose={fermer}>
    <form class="idt" onsubmit={(e) => envoyer(e, confirmer)}>
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      <div class="plbls-field">
        <label class="plbls-field__label" for="id-code">Code reçu par e-mail</label>
        <input id="id-code" class="plbls-input v-mono" bind:value={code} inputmode="numeric" autocomplete="one-time-code" pattern="\s*[0-9]&#123;6&#125;\s*" title="6 chiffres" aria-describedby="id-code-aide" required />
        <span class="plbls-field__aide" id="id-code-aide">Envoyé à {email}, valable 10 minutes. Regarde aussi dans les indésirables.</span>
      </div>
      <div class="v-actions">
        <Bouton variante="contour" onclick={() => ((ouvert = 'email'), (erreur = code = ''))}>Changer d’adresse</Bouton>
        <Bouton type="submit" {occupe}>Confirmer</Bouton>
      </div>
    </form>
  </Modal>
{/if}

<style>
  .idt { display: flex; flex-direction: column; gap: 16px; }
</style>
