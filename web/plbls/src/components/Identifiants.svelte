<script lang="ts">
  import { Alerte, Attente, Bouton, Interrupteur, Modal } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { ApiError, requestAt } from '../../../apps/estompe/lib/api'
  import { config } from '../../../socle/lib/config'
  import { Lecture } from '../../../socle/lib/lecture.svelte'
  import { platform, type CleCreee, type OptionsCle } from '../../../socle/lib/platform'
  import { copier } from '../../../apps/estompe/lib/serveurs'
  import { messageOf, notify } from '../../../socle/lib/ui'
  import CodeQr from '../../../socle/components/CodeQr.svelte'

  interface Cle { id: string; credential_id: string | null; name: string; created_at: number | null }
  interface Compte { email: string; email_editable: boolean; password_length?: { min: number; max: number }; otp: boolean; recent_login: boolean; recovery_codes: number | null; passkeys: { rp_id: string; keys: Cle[] } | null }

  let { nom }: { nom: string } = $props()

  const compte = new Lecture(() => requestAt<Compte>(config.gatewayUrl, 'GET', '/auth/account'), 'Ton compte n’a pas pu être lu.')
  onMount(() => void compte.lire())

  let ouvert = $state<'' | 'mdp' | 'email' | 'code' | 'otp' | 'otp-code' | 'otp-retrait' | 'secours' | 'codes' | 'cle' | 'cle-retrait'>('')
  let occupe = $state(false)
  let erreur = $state('')
  let actuel = $state('')
  let otp = $state('')
  let nouveau = $state('')
  let email = $state('')
  let code = $state('')
  let montrer = $state(false)
  let secret = $state({ uri: '', secret: '' })
  let nomCle = $state('')
  let cible = $state<Cle | null>(null)
  let codes = $state<string[]>([])
  const cles = $derived(compte.data?.passkeys)
  const clesPossibles = $derived(!!cles && (!!platform.creerCle || ('PublicKeyCredential' in window && 'parseCreationOptionsFromJSON' in PublicKeyCredential && `.${location.hostname}`.endsWith(`.${cles.rp_id}`))))
  const type = $derived(montrer ? 'text' : 'password')

  function ouvrir(quoi: Exclude<typeof ouvert, ''>) {
    fermer()
    ouvert = quoi
  }
  function fermer() {
    ouvert = ''
    erreur = actuel = otp = nouveau = email = code = nomCle = ''
    secret = { uri: '', secret: '' }
    cible = null
    codes = []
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
  async function preparerOtp() {
    secret = await appeler('otp', { current_password: actuel })
    actuel = ''
    ouvert = 'otp-code'
  }
  async function activerOtp() {
    const r = await appeler<{ recovery_codes: string[] }>('otp/confirm', { code })
    if (compte.data) compte.data = { ...compte.data, otp: true }
    notify.ok('Double authentification activée')
    montrerCodes(r.recovery_codes)
  }
  async function refaireCodes() {
    montrerCodes((await appeler<{ recovery_codes: string[] }>('recovery-codes', { current_password: actuel, otp })).recovery_codes)
  }
  function montrerCodes(recus: string[]) {
    fermer()
    if (compte.data) compte.data = { ...compte.data, recovery_codes: recus.length || null }
    if (!recus.length) return notify.fail('Les codes de secours n’ont pas pu être créés. Refais-les depuis cette page.')
    codes = recus.map((c) => c.match(/.{4}/g)!.join('-'))
    ouvert = 'codes'
  }
  async function retirerOtp() {
    await appeler('otp/remove', compte.data?.recent_login ? {} : { current_password: actuel, otp })
    if (compte.data) compte.data = { ...compte.data, otp: false, recovery_codes: null }
    fermer()
    notify.ok('Double authentification retirée')
  }
  const appareil = () => [/Android/, /iPhone/, /iPad/, /Windows/, /Mac/].find((r) => r.test(navigator.userAgent))?.source ?? ''
  const oublier = async (rpId: string, credentialId: string | null) => {
    if (credentialId && !platform.creerCle && 'signalUnknownCredential' in PublicKeyCredential) await PublicKeyCredential.signalUnknownCredential({ rpId, credentialId }).catch(() => {})
  }
  async function creerCleWeb(options: OptionsCle): Promise<CleCreee> {
    const cle = (await navigator.credentials.create({ publicKey: PublicKeyCredential.parseCreationOptionsFromJSON(options) })) as PublicKeyCredential
    const { clientDataJSON, attestationObject } = (cle.toJSON() as RegistrationResponseJSON).response
    return { id: cle.id, client_data: clientDataJSON, attestation_object: attestationObject }
  }
  async function ajouterCle() {
    const options = await appeler<OptionsCle>('passkey', { current_password: actuel, otp })
    let cle: CleCreee
    try {
      cle = await (platform.creerCle ?? creerCleWeb)(options)
    } catch (x) {
      otp = ''
      const nom = (x as Error).name
      throw new ApiError(0, 'passkey', nom === 'InvalidStateError' ? 'Cet appareil a déjà une clé d’accès pour ton compte.' : nom === 'NotAllowedError' ? 'L’ajout a été annulé. Tu peux réessayer.' : 'Cet appareil n’a pas pu créer la clé d’accès.')
    }
    try {
      await appeler('passkey/confirm', { name: nomCle, client_data: cle.client_data, attestation_object: cle.attestation_object })
    } catch (x) {
      otp = ''
      if (x instanceof ApiError && x.status >= 400 && x.status < 500) await oublier(options.rp.id, cle.id)
      throw x
    }
    fermer()
    notify.ok('Clé d’accès ajoutée')
    void compte.lire()
  }
  async function retirerCle() {
    const { id, credential_id } = cible!
    await appeler('passkey/remove', { current_password: actuel, otp, id })
    const { rp_id, keys } = compte.data!.passkeys!
    compte.data = { ...compte.data!, passkeys: { rp_id, keys: keys.filter((c) => c.id !== id) } }
    fermer()
    notify.ok('Clé d’accès retirée')
    if (clesPossibles) await oublier(rp_id, credential_id)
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
  <div class="p-ligne">
    <span class="p-grow"><span class="p-nom">Double authentification : {compte.data.otp ? 'activée' : 'désactivée'}</span><span class="v-note">Un code de ton téléphone est demandé en plus du mot de passe.</span></span>
    {#if compte.data.otp}<Bouton variante="contour" compact aria-label="Retirer la double authentification" onclick={() => ouvrir('otp-retrait')}>Retirer</Bouton>
    {:else}<Bouton variante="contour" compact aria-label="Activer la double authentification" onclick={() => ouvrir('otp')}>Activer</Bouton>{/if}
  </div>
  {#if compte.data.otp}
    <div class="p-ligne">
      <span class="p-grow"><span class="p-nom">Codes de secours : {compte.data.recovery_codes ?? 'aucun'}</span><span class="v-note">Pour te connecter si tu perds ton téléphone. Chaque code sert une fois.</span></span>
      <Bouton variante="contour" compact aria-label={compte.data.recovery_codes == null ? 'Créer des codes de secours' : 'Refaire les codes de secours'} onclick={() => ouvrir('secours')}>{compte.data.recovery_codes == null ? 'Créer' : 'Refaire'}</Bouton>
    </div>
  {/if}
  {#if cles}
    <div class="p-ligne">
      <span class="p-grow"><span class="p-nom">Clés d’accès</span><span class="v-note">Pour te connecter avec ton empreinte, ton visage ou le code de ton appareil, sans mot de passe.{#if !clesPossibles} Pour en ajouter une, ouvre {cles.rp_id} dans un navigateur à jour.{/if}</span></span>
      {#if clesPossibles}<Bouton variante="contour" compact aria-label="Ajouter une clé d’accès" onclick={() => (ouvrir('cle'), (nomCle = appareil()))}>Ajouter</Bouton>{/if}
    </div>
    {#each cles.keys as c (c.id)}
      <div class="p-ligne">
        <span class="p-grow"><span class="p-nom">{c.name}</span>{#if c.created_at}<span class="v-note">Clé d’accès ajoutée le {new Date(c.created_at).toLocaleDateString('fr-FR', { dateStyle: 'long' })}</span>{/if}</span>
        <Bouton variante="contour" compact aria-label="Retirer la clé d’accès {c.name}" onclick={() => (ouvrir('cle-retrait'), (cible = c))}>Retirer</Bouton>
      </div>
    {/each}
  {/if}
{:else}
  <div class="p-ligne"><Attente texte="Lecture de ton compte…" erreur={compte.erreur} reessayer={compte.lire} /></div>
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

{#snippet demande(titre: string, texte: string, bouton: string, action: () => Promise<void>, danger = false)}
  <Modal title={titre} onclose={fermer}>
    <form class="idt" onsubmit={(e) => envoyer(e, action)}>
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      <p class="v-note">{texte}</p>
      {#if ouvert === 'cle'}
        <div class="plbls-field">
          <label class="plbls-field__label" for="id-cle">Nom de la clé</label>
          <input id="id-cle" class="plbls-input" bind:value={nomCle} maxlength="60" aria-describedby="id-cle-aide" required />
          <span class="plbls-field__aide" id="id-cle-aide">Pour la reconnaître dans la liste, par exemple le nom de l’appareil.</span>
        </div>
      {/if}
      {#if ouvert !== 'otp-retrait' || !compte.data?.recent_login}
        {@render preuve()}
        <Interrupteur bind:checked={montrer}>Afficher le mot de passe</Interrupteur>
      {/if}
      <div class="v-actions">
        <Bouton variante="contour" onclick={fermer}>Annuler</Bouton>
        <Bouton type="submit" {danger} {occupe}>{bouton}</Bouton>
      </div>
    </form>
  </Modal>
{/snippet}

{#if ouvert === 'mdp'}
  <Modal title="Changer mon mot de passe" onclose={fermer}>
    <form class="idt" onsubmit={(e) => envoyer(e, changerMotDePasse)}>
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      <input type="text" name="username" autocomplete="username" value={compte.data?.email || nom} hidden readonly />
      {@render preuve()}
      <div class="plbls-field">
        <label class="plbls-field__label" for="id-nouveau">Nouveau mot de passe</label>
        <input id="id-nouveau" class="plbls-input" {type} bind:value={nouveau} autocomplete="new-password" autocapitalize="none" spellcheck="false" minlength={compte.data?.password_length?.min} maxlength={compte.data?.password_length?.max} aria-describedby="id-nouveau-aide" required />
        <span class="plbls-field__aide" id="id-nouveau-aide">{#if compte.data?.password_length}Au moins {compte.data.password_length.min} caractères. {/if}Tes autres appareils seront déconnectés.</span>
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
{:else if ouvert === 'otp'}
  {@render demande('Activer la double authentification', 'Il te faut une application de codes sur ton téléphone, par exemple Google Authenticator ou Aegis.', 'Continuer', preparerOtp)}
{:else if ouvert === 'otp-code'}
  <Modal title="Activer la double authentification" onclose={fermer}>
    <form class="idt" onsubmit={(e) => envoyer(e, activerOtp)}>
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      <p class="v-note">Scanne ce code avec ton application, ou copie la clé si l’application est sur cet appareil.</p>
      <CodeQr texte={secret.uri} label="QR code de la double authentification" />
      <div class="p-ligne">
        <span class="p-grow v-mono idt-secret">{secret.secret.match(/.{1,4}/g)?.join(' ')}</span>
        <Bouton variante="contour" compact onclick={async () => ((await copier(Promise.resolve(secret.secret))) ? notify.ok('Clé copiée') : notify.fail('La clé n’a pas pu être copiée'))}>Copier la clé</Bouton>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="id-code">Code affiché par l’application</label>
        <input id="id-code" class="plbls-input v-mono" bind:value={code} inputmode="numeric" autocomplete="one-time-code" aria-describedby="id-code-aide" required />
        <span class="plbls-field__aide" id="id-code-aide">Tu recevras ensuite des codes de secours, au cas où tu perdrais ce téléphone.</span>
      </div>
      <div class="v-actions">
        <Bouton variante="contour" onclick={fermer}>Annuler</Bouton>
        <Bouton type="submit" {occupe}>Activer</Bouton>
      </div>
    </form>
  </Modal>
{:else if ouvert === 'otp-retrait'}
  {@render demande('Retirer la double authentification', `Ton mot de passe suffira de nouveau pour te connecter, et tes codes de secours ne serviront plus.${compte.data?.recent_login ? '' : ' Téléphone perdu ? Déconnecte-toi, reconnecte-toi avec un code de secours, puis reviens ici dans les dix minutes.'}`, 'Retirer', retirerOtp, true)}
{:else if ouvert === 'secours'}
  {@render demande(compte.data?.recovery_codes == null ? 'Créer des codes de secours' : 'Refaire les codes de secours', 'Douze nouveaux codes vont s’afficher. Les anciens ne marcheront plus.', 'Continuer', refaireCodes)}
{:else if ouvert === 'codes'}
  <Modal title="Tes codes de secours" onclose={fermer}>
    <div class="idt">
      <p class="v-note">Garde-les hors de ce téléphone : ils ne seront plus affichés. À la connexion, le numéro du code à donner est indiqué.</p>
      <ol class="idt-codes v-mono">{#each codes as c (c)}<li>{c}</li>{/each}</ol>
      <div class="v-actions">
        <Bouton variante="contour" onclick={async () => ((await copier(Promise.resolve(codes.map((c, i) => `${i + 1}. ${c}`).join('\n')))) ? notify.ok('Codes copiés') : notify.fail('Les codes n’ont pas pu être copiés'))}>Copier</Bouton>
        <Bouton onclick={fermer}>C’est noté</Bouton>
      </div>
    </div>
  </Modal>
{:else if ouvert === 'cle'}
  {@render demande('Ajouter une clé d’accès', 'Ton appareil te demandera ensuite ton empreinte, ton visage ou son code.', 'Continuer', ajouterCle)}
{:else if ouvert === 'cle-retrait'}
  {@render demande(`Retirer « ${cible?.name} »`, 'Tu ne pourras plus te connecter avec cette clé d’accès.', 'Retirer', retirerCle, true)}
{/if}

<style>
  .idt-codes { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 8px 24px; margin: 0; padding-left: 2.4em; list-style: decimal; }
  .idt-secret { overflow-wrap: anywhere; }
  .idt { display: flex; flex-direction: column; gap: 16px; }
</style>
