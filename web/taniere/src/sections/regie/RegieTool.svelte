<script lang="ts">
  import { Alerte, Bouton, confirmer } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { messageOf, notify } from '$plbls/lib/ui'
  import { regieApi, type Suggestion, type Tool, type ToolInput } from './regie'

  let { outil, modele, onenregistre, onretire, onannuler }: {
    outil?: Tool
    modele?: Suggestion
    onenregistre: (o: Tool) => Promise<string>
    onretire?: () => Promise<void>
    onannuler?: () => void
  } = $props()

  const depart = untrack(() => outil ?? { id: '', kind: modele?.kind ?? 'autre', name: modele?.name ?? '', role: modele?.role ?? '', address: modele?.address ?? '', enabled: true, has_key: false, user: '', has_password: false })
  const libre = depart.kind === 'autre'
  const qbittorrent = depart.kind === 'qbittorrent'
  const cleRequise = ['radarr', 'sonarr', 'lidarr', 'prowlarr', 'cross-seed'].includes(depart.kind)
  const id = $props.id()

  let nom = $state(depart.name)
  let role = $state(depart.role)
  let adresse = $state(depart.address)
  let cle = $state('')
  let cleTouchee = $state(false)
  let voir = $state(false)
  let compte = $state(depart.user)
  let motDePasse = $state('')
  let motTouche = $state(false)
  let occupe = $state(false)
  let erreur = $state('')
  let resultat = $state('')
  const gardee = $derived(!!outil?.has_key && !cleTouchee)

  async function basculerCle() {
    if (!voir && gardee && outil) {
      try { cle = (await regieApi.toolSecret(outil.id)).key } catch (e) { notify.error(e, 'La clé n’a pas pu être lue'); return }
    }
    voir = !voir
    if (!voir && gardee) cle = ''
  }

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault()
    occupe = true
    erreur = resultat = ''
    const corps: ToolInput = { address: adresse, ...(libre ? { name: nom, role } : {}), ...(cleTouchee ? { key: cle } : {}), ...(qbittorrent ? { user: compte, ...(motTouche ? { password: motDePasse } : {}) } : {}) }
    try {
      const rendu = outil ? await regieApi.setTool(outil.id, corps) : await regieApi.addTool({ kind: depart.kind, ...corps })
      cle = motDePasse = ''
      cleTouchee = motTouche = voir = false
      resultat = await onenregistre(rendu)
    } catch (err) { erreur = messageOf(err, 'Ce réglage n’a pas pu être enregistré.') } finally { occupe = false }
  }

  async function retirer() {
    if (!outil) return
    const ok = await confirmer({ titre: `Retirer ${outil.name} ?`, message: `${outil.name} continue de tourner sur le serveur. Seuls son adresse et sa clé sont oubliées ici. Pour les garder, éteins-le plutôt.`, action: 'Retirer', destructif: true })
    if (!ok) return
    occupe = true
    try { await regieApi.removeTool(outil.id); await onretire?.() } catch (e) { notify.error(e, `${outil.name} n’a pas pu être retiré`) } finally { occupe = false }
  }
</script>

<form class="rg-form" aria-label={outil ? `Réglages de ${outil.name}` : `Ajouter ${depart.name || 'un outil'}`} onsubmit={enregistrer}>
  <div class="rg-champs">
    {#if libre}
      <label class="plbls-field"><span>Nom</span><input class="plbls-input" name="nom" required maxlength="60" autocomplete="off" bind:value={nom} /></label>
      <label class="plbls-field"><span>À quoi il sert (facultatif)</span><input class="plbls-input" name="role" maxlength="80" autocomplete="off" bind:value={role} /></label>
    {/if}
    <label class="plbls-field"><span>Adresse</span><input class="plbls-input rg-mono" name="adresse" type="url" inputmode="url" required maxlength="300" placeholder="http://nom:port" autocomplete="off" autocorrect="off" autocapitalize="none" spellcheck="false" bind:value={adresse} /></label>
    <label class="plbls-field"><span>{cleRequise || qbittorrent ? 'Clé d’API' : 'Clé d’API, s’il en a une'}</span><input class="plbls-input rg-mono" name="cle" type={voir ? 'text' : 'password'} required={cleRequise && !gardee} maxlength="500" placeholder={gardee ? 'Déjà enregistrée' : ''} autocomplete="off" autocorrect="off" autocapitalize="none" spellcheck="false" aria-describedby="{id}-aide" bind:value={cle} oninput={() => (cleTouchee = true)} /></label>
    {#if qbittorrent}
      <label class="plbls-field"><span>Compte, sans clé</span><input class="plbls-input" name="compte" maxlength="200" autocomplete="off" autocorrect="off" autocapitalize="none" spellcheck="false" bind:value={compte} /></label>
      <label class="plbls-field"><span>Mot de passe, sans clé</span><input class="plbls-input" name="mot-de-passe" type="password" maxlength="500" placeholder={outil?.has_password && !motTouche ? 'Déjà enregistré' : ''} autocomplete="off" bind:value={motDePasse} oninput={() => (motTouche = true)} /></label>
    {/if}
  </div>
  <p class="v-note" id="{id}-aide">
    {#if outil && !outil.enabled}Éteint : {outil.name} n’apparaît plus ailleurs dans Médias. Ses réglages sont gardés pour quand tu le remettras.
    {:else if qbittorrent}La clé suffit depuis qBittorrent 5.2 (Préférences, WebUI, API Key). Avant, donne plutôt le compte et le mot de passe.
    {:else if cleRequise}La clé se trouve dans les réglages de {depart.name}{depart.kind === 'cross-seed' ? ', ou avec sa commande « cross-seed api-key »' : ', page General'}.
    {:else}Tanière vérifie que cet outil répond, et le range dans « À traiter » s’il tombe.{/if}
  </p>
  {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
  <p class="rg-resultat" role="status">{resultat}</p>
  <div class="ad-rang">
    <Bouton type="submit" {occupe}>{outil ? 'Enregistrer' : 'Ajouter'}</Bouton>
    {#if gardee || cle}<Bouton variante="discret" onclick={() => void basculerCle()}>{voir ? 'Cacher la clé' : 'Voir la clé'}</Bouton>{/if}
    <span class="ad-grow"></span>
    {#if outil}<Bouton variante="discret" danger disabled={occupe} onclick={() => void retirer()}>Retirer</Bouton>
    {:else}<Bouton variante="discret" onclick={onannuler}>Annuler</Bouton>{/if}
  </div>
</form>

<style>
  .rg-form { display: flex; flex-direction: column; gap: 16px; }
  .rg-form p { margin: 0; }
  .rg-champs { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; }
  .rg-mono { font-family: var(--f-mono); }
  .rg-resultat { font-size: 14px; font-weight: 600; }
  .rg-resultat:empty { display: none; }
  @media (max-width: 720px) { .rg-champs { grid-template-columns: minmax(0, 1fr); } }
</style>
