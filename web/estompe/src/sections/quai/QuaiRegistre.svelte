<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import { dateHeure, digestCourt, ORGANISATION_DEFAUT, ORGANISATION_VALIDE, quaiApi, raisonRegistre, servicesAssociables, type DroitsQuai, type ImageRegistre, type Nettoyage, type Registre } from './quai'

  let { droits }: { droits: DroitsQuai } = $props()

  let registre = $state.raw<Registre | null>(null)
  let lu = $state(false)
  let failed = $state(false)
  let images = $state.raw<ImageRegistre[] | null>(null)
  let raisonImages = $state('')
  let services = $state.raw<string[]>([])
  let associations = $state<Record<string, string>>({})
  let jeton = $state('')
  let organisation = $state(ORGANISATION_DEFAUT)
  let formulaire = $state(false)
  let garder = $state<number | null | undefined>(null)
  let apercu = $state.raw<Nettoyage | null>(null)
  let resultat = $state.raw<Nettoyage | null>(null)
  let busy = $state('')

  const organisationValide = $derived(!organisation.trim() || ORGANISATION_VALIDE.test(organisation.trim()))
  const garde = $derived(typeof garder === 'number' && !Number.isNaN(garder) ? garder : null)
  const garderValide = $derived(garde === null || (Number.isInteger(garde) && garde >= 1 && garde <= 50))

  async function chargerImages() {
    try {
      images = (await quaiApi.imagesRegistre()).images
      raisonImages = ''
    } catch (e) {
      images = []
      raisonImages = `${raisonRegistre(e, 'La liste des images est indisponible')}.`
    }
  }

  async function load() {
    try {
      registre = (await quaiApi.registre()).registry
      lu = true
      failed = false
      if (registre) organisation = registre.organization
    } catch (e) { failed = true; notify.error(e, 'L’état du registre est indisponible'); return }
    if (registre) void chargerImages()
    else images = null
    if (droits.administrer) quaiApi.services().then((s) => (services = s.services.map((x) => x.name)), () => {})
  }
  $effect(() => { void load() })

  async function connecter() {
    if (!jeton.trim() || !organisationValide) return
    busy = 'connexion'
    try {
      registre = (await quaiApi.connecterRegistre(jeton, organisation)).registry
      jeton = ''
      formulaire = false
      notify.ok('Registre connecté.')
      if (registre) { organisation = registre.organization; void chargerImages() }
    } catch (e) { notify.error(e, 'La connexion à GitHub a échoué') } finally { busy = '' }
  }

  async function deconnecter() {
    if (!(await confirmer({ titre: 'Déconnecter le registre ?', message: 'Le jeton GitHub est supprimé du coffre. Les images privées ne pourront plus être tirées jusqu’à une nouvelle connexion.', action: 'Déconnecter', destructif: true }))) return
    busy = 'deconnexion'
    try {
      await quaiApi.deconnecterRegistre()
      registre = null
      images = null
      notify.ok('Registre déconnecté.')
    } catch (e) { notify.error(e, 'La déconnexion a échoué') } finally { busy = '' }
  }

  async function associer(img: ImageRegistre) {
    const service = associations[img.name]
    if (!service) return
    if (!(await confirmer({ titre: `Associer ${img.name} à ${service} ?`, message: `La définition de ${service} prend l’image ${img.image}. Ses conteneurs restent sur l’ancienne image jusqu’au prochain déploiement.`, action: 'Associer' }))) return
    busy = `a:${img.name}`
    try {
      await quaiApi.associerImage(service, img.image)
      associations[img.name] = ''
      notify.ok(`Image associée à ${service}.`)
      void chargerImages()
    } catch (e) { notify.error(e, 'L’association a échoué') } finally { busy = '' }
  }

  async function previsualiser() {
    if (!garderValide) return
    busy = 'apercu'
    resultat = null
    try { apercu = await quaiApi.nettoyer(garde, true) } catch (e) { notify.error(e, 'L’aperçu du nettoyage est indisponible') } finally { busy = '' }
  }

  async function nettoyer() {
    if (!apercu) return
    const n = apercu.removed.length
    if (!(await confirmer({ titre: `Supprimer ${n} ${n > 1 ? 'images' : 'image'} ?`, message: `Les ${apercu.keep} dernières versions déployées de chaque service sont gardées, ainsi que les images en cours d’utilisation.`, action: 'Supprimer', destructif: true }))) return
    busy = 'nettoyage'
    try {
      resultat = await quaiApi.nettoyer(apercu.keep, false)
      apercu = null
      notify.ok(`${resultat.removed.length} ${resultat.removed.length > 1 ? 'images supprimées' : 'image supprimée'}.`)
    } catch (e) { notify.error(e, 'Le nettoyage a échoué') } finally { busy = '' }
  }
</script>

<div class="film-page qa-page">
  <div class="film-filters">
    <h2 class="v-titre film-filters-title">Registre</h2>
    <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={!!busy} onclick={() => void load()}><Icon name="actualise" size={14} /> Actualiser</button>
  </div>
  {#if !lu}
    {#if failed}<div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">L’état du registre n’a pas pu être lu.</p></div>{:else}<Loader />{/if}
  {:else}
    <section class="qa-carte qa-pile" aria-labelledby="qa-titre-connexion">
      <h3 id="qa-titre-connexion" class="v-titre qa-petit-titre">Connexion à GitHub</h3>
      {#if registre}
        <dl class="qa-def">
          <dt>Registre</dt><dd class="v-mono">{registre.host}</dd>
          <dt>Organisation</dt><dd class="v-mono">{registre.organization}</dd>
          <dt>Compte</dt><dd class="v-mono">{registre.username}</dd>
          <dt>Jeton</dt><dd>enregistré le {dateHeure(registre.updated_at)}{registre.updated_by ? ` par ${registre.updated_by}` : ''}</dd>
          <dt>Vérifié</dt><dd>{dateHeure(registre.checked_at)}</dd>
        </dl>
      {:else}
        <p class="v-note">Aucune connexion : Quai ne tire que des images publiques et le déploiement se fait par saisie du tag.</p>
      {/if}
      {#if droits.administrer}
        {#if !registre || formulaire}
          <form class="qa-pile" onsubmit={(e) => { e.preventDefault(); void connecter() }}>
            <label class="plbls-field qa-champ"><span class="plbls-field__label">Jeton d’accès personnel (classique, droit read:packages)</span>
              <input class="plbls-input v-mono" type="password" bind:value={jeton} required autocomplete="new-password" spellcheck="false" />
            </label>
            <label class="plbls-field qa-champ"><span class="plbls-field__label">Organisation</span>
              <input class="plbls-input v-mono" bind:value={organisation} placeholder={ORGANISATION_DEFAUT} maxlength="39" autocomplete="off" spellcheck="false" aria-invalid={!organisationValide} />
            </label>
            {#if !organisationValide}<p class="v-note qa-rouge">Lettres, chiffres et tirets, 39 caractères au plus.</p>{/if}
            <div class="qa-boutons">
              <button type="submit" class="plbls-button" disabled={!!busy || !jeton.trim() || !organisationValide}>{registre ? 'Remplacer le jeton' : 'Connecter'}</button>
              {#if registre}<button type="button" class="plbls-button plbls-button--discret" onclick={() => { formulaire = false; jeton = '' }}>Annuler</button>{/if}
            </div>
          </form>
        {:else}
          <div class="qa-boutons">
            <button class="plbls-button plbls-button--contour" disabled={!!busy} onclick={() => (formulaire = true)}>Changer le jeton</button>
            <button class="plbls-button plbls-button--contour plbls-button--danger" disabled={!!busy} onclick={() => void deconnecter()}>Déconnecter</button>
          </div>
        {/if}
      {/if}
    </section>

    {#if registre}
      <section class="qa-pile" aria-labelledby="qa-titre-images">
        <h3 id="qa-titre-images" class="v-titre qa-moyen">Images de {registre.organization}</h3>
        {#if images === null}
          <Loader />
        {:else if raisonImages}
          <p class="v-note">{raisonImages}</p>
        {:else if !images.length}
          <p class="v-note">Aucune image conteneur dans l’organisation.</p>
        {:else}
          <div class="qa-table-cadre">
            <table class="qa-table qa-images">
              <thead><tr><th scope="col">Image</th><th scope="col">Mise à jour</th><th scope="col">Services</th>{#if droits.administrer}<th scope="col">Associer</th>{/if}</tr></thead>
              <tbody>
                {#each images as img (img.name)}
                  {@const libres = servicesAssociables(img, services)}
                  <tr>
                    <td><strong>{img.name}</strong><div class="v-mono qa-petit">{img.image}</div></td>
                    <td class="qa-nowrap">{dateHeure(img.updated_at)}</td>
                    <td>{#each img.services as s, i (s)}{i ? ', ' : ''}<a href={hrefs.quai('service', s)}>{s}</a>{:else}<span class="v-note">aucun</span>{/each}</td>
                    {#if droits.administrer}
                      <td>
                        {#if libres.length}
                          <div class="qa-associer">
                            <select class="plbls-select" aria-label="Service à associer à {img.name}" bind:value={associations[img.name]}>
                              <option value="">Service…</option>
                              {#each libres as s (s)}<option value={s}>{s}</option>{/each}
                            </select>
                            <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={!!busy || !associations[img.name]} onclick={() => void associer(img)}>Associer</button>
                          </div>
                        {:else}
                          <span class="v-note">—</span>
                        {/if}
                      </td>
                    {/if}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </section>
    {/if}

    {#if droits.administrer}
      <section class="qa-carte qa-pile" aria-labelledby="qa-titre-nettoyage">
        <h3 id="qa-titre-nettoyage" class="v-titre qa-petit-titre">Nettoyage des images</h3>
        <p class="v-note">Supprime les images locales des services qui ne servent plus, en gardant pour chacun les dernières versions déployées (retour arrière) et toute image utilisée par un conteneur.</p>
        <form class="qa-boutons" onsubmit={(e) => { e.preventDefault(); void previsualiser() }}>
          <label class="plbls-field qa-garder"><span class="plbls-field__label">Versions gardées par service</span>
            <input class="plbls-input" type="number" min="1" max="50" step="1" placeholder="défaut du serveur" bind:value={garder} oninput={() => (apercu = null)} />
          </label>
          <button type="submit" class="plbls-button plbls-button--contour" disabled={!!busy || !garderValide}>Aperçu</button>
        </form>
        {#if apercu}
          {#if !apercu.removed.length}
            <p class="v-note">Aucune image à supprimer ({apercu.kept} gardées, {apercu.keep} versions par service).</p>
          {:else}
            <p class="v-note">{apercu.removed.length} {apercu.removed.length > 1 ? 'images seraient supprimées' : 'image serait supprimée'}, {apercu.kept} gardées ({apercu.keep} versions par service).</p>
            <ul class="qa-liste-images">
              {#each apercu.removed as r (r.id)}
                <li><span class="v-mono" title={r.id}>{digestCourt(r.id)}</span> · {r.service}{#if r.references.length}<div class="v-mono qa-petit">{r.references.join(', ')}</div>{/if}</li>
              {/each}
            </ul>
            <button class="plbls-button plbls-button--danger qa-bascule" disabled={!!busy} onclick={() => void nettoyer()}>Supprimer {apercu.removed.length} {apercu.removed.length > 1 ? 'images' : 'image'}</button>
          {/if}
        {/if}
        {#if resultat}
          <p class="v-note">{resultat.removed.length} {resultat.removed.length > 1 ? 'images supprimées' : 'image supprimée'}, {resultat.kept} gardées.</p>
          {#each resultat.errors as er (er.id)}
            <p class="v-note qa-rouge"><span class="v-mono">{digestCourt(er.id)}</span> : {er.message}</p>
          {/each}
        {/if}
      </section>
    {/if}
  {/if}
</div>

<style>
  .qa-pile { display: flex; flex-direction: column; gap: var(--espace-3); }
  .qa-def { display: grid; grid-template-columns: minmax(120px, max-content) 1fr; gap: 8px 20px; margin: 0; font-size: 14px; }
  .qa-def dt { color: var(--gris); }
  .qa-def dd { margin: 0; overflow-wrap: anywhere; }
  .qa-champ { max-width: 480px; }
  .qa-champ input { width: 100%; box-sizing: border-box; }
  .qa-boutons { display: flex; flex-wrap: wrap; gap: 10px; align-items: flex-end; }
  .qa-garder input { width: 160px; }
  .qa-images { min-width: 720px; }
  .qa-nowrap { white-space: nowrap; }
  .qa-associer { display: flex; gap: var(--espace-2); align-items: center; }
  .qa-liste-images { margin: 0; padding-left: 20px; font-size: 14px; display: flex; flex-direction: column; gap: 6px; max-height: 280px; overflow-y: auto; }
  .qa-bascule { align-self: flex-start; }
</style>
