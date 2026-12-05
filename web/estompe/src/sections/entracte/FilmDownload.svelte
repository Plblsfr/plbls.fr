<script lang="ts">
  import { filmsApi } from '../../lib/api'
  import { platform, platformReady } from '../../lib/platform'
  import { hrefs } from '../../lib/route.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { notify } from '../../lib/ui'
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import Modal from '../../components/Modal.svelte'
  import { fullTitle, trackName, type FilmDetail, type FilmItem, type Quality } from './films'
  import { enregistrements, horsLigne } from './telechargements.svelte'
  import { choixQualites, etatLisible, lisible, qualiteRetenue, retenirQualite, taille } from './telechargements'

  let { item, saison = [], compact = false }: { item: FilmItem; saison?: FilmItem[]; compact?: boolean } = $props()

  const store = () => { try { return localStorage } catch { return null } }
  let ouvert = $state(false)
  let detail = $state<FilmDetail | null>(null)
  let qualite = $state<Quality>('720p')
  let audio = $state(0)
  let tout = $state(false)
  let libre = $state<number | null>(null)
  let envoi = $state(false)
  let destination = $state<'app' | 'fichier'>('app')

  const fichierPossible = !platformReady() || platform.enregistrementFichier !== false
  const f = $derived(enregistrements.de(item.id))
  const versFichier = $derived(fichierPossible && destination === 'fichier')

  const t = $derived(horsLigne.de(item.id))
  const pret = $derived(!!t && lisible(t, Date.now()))
  const restants = $derived(saison.filter((e) => e.available !== false && e.id !== item.id && !horsLigne.de(e.id)))
  const choix = $derived(choixQualites(detail?.qualities, item.duration))
  const parEpisode = $derived(choix.find((c) => c.q === qualite)?.octets ?? 0)
  const total = $derived(parEpisode + (tout && !versFichier ? restants.reduce((s, e) => s + (e.duration / Math.max(1, item.duration)) * parEpisode, 0) : 0))
  const pct = $derived(t && t.etat === 'telechargement' && (t.taille ?? t.estimee) > 0 ? Math.floor((t.recu / (t.taille ?? t.estimee)) * 100) : t?.etat === 'preparation' ? Math.floor(t.avancement * 100) : null)
  const pctFichier = $derived(f && !f.erreur ? Math.floor(f.avancement * 100) : null)
  const libelle = $derived(pret ? 'Téléchargé' : t?.etat === 'erreur' ? 'Échec du téléchargement' : t ? `Téléchargement${pct !== null ? ` ${pct} %` : ''}` : f ? (f.erreur ? 'Échec de la préparation' : `Préparation ${pctFichier} %`) : 'Télécharger')

  async function ouvrir() {
    ouvert = true
    if (t || f) return
    detail = null
    libre = null
    try {
      detail = await filmsApi.item(item.id)
      qualite = qualiteRetenue(store(), detail.qualities)
      audio = 0
      libre = await horsLigne.libre()
    } catch (e) { notify.error(e, 'Ce titre est indisponible'); ouvert = false }
  }

  async function lancer() {
    if (!detail) return
    envoi = true
    retenirQualite(store(), qualite)
    try {
      if (versFichier) {
        await enregistrements.ajouter(detail, qualite, audio)
        ouvert = false
        return
      }
      await horsLigne.ajouter(detail, qualite, audio)
      if (tout) for (const e of restants) await horsLigne.ajouter(e, qualite, 0).catch(() => {})
      ouvert = false
    } catch (e) { notify.error(e, 'Le téléchargement n’a pas pu commencer') } finally { envoi = false }
  }

  async function enregistrer() {
    if (!t) return
    try {
      await enregistrements.ajouter(t.item, t.quality, t.audio)
      ouvert = false
    } catch (e) { notify.error(e, 'L’enregistrement du fichier n’a pas pu commencer') }
  }

  async function supprimer() {
    if (!t) return
    const ok = await confirmer({ titre: `Supprimer « ${fullTitle(t.item)} » de cet appareil ?`, message: t.etat === 'pret' ? `${taille(t.taille)} seront libérés. Tu pourras le télécharger de nouveau.` : 'Le téléchargement en cours sera abandonné.', action: 'Supprimer', destructif: true })
    if (!ok) return
    await horsLigne.retirer(t.id)
    ouvert = false
  }
</script>

{#if compact}
  <button class="watch-btn film-dl-mini" class:fait={pret} onclick={ouvrir} aria-label="{libelle} : {fullTitle(item)}" title={libelle}>
    <Icon name={pret ? 'ok' : 'telecharge'} size={16} />{#if pct !== null && !pret}<span class="v-mono film-dl-pct">{pct} %</span>{:else if !t && pctFichier !== null}<span class="v-mono film-dl-pct">{pctFichier} %</span>{/if}
  </button>
{:else}
  <button class="plbls-button film-btn-clair" onclick={ouvrir}><Icon name={pret ? 'ok' : 'telecharge'} size={18} /> {libelle}</button>
{/if}

{#if ouvert}
  <Modal title={t ? fullTitle(t.item) : `Télécharger « ${fullTitle(item)} »`} onclose={() => (ouvert = false)}>
    <div class="film-dl">
      {#if t}
        <p>{etatLisible(t, Date.now())}</p>
        {#if t.etat === 'telechargement' || t.etat === 'preparation'}
          <progress class="film-dl-barre" max="100" value={pct ?? 0}></progress>
          <p class="v-note">Qualité {t.quality === 'original' ? 'originale' : t.quality}. Le téléchargement continue tant que l’app reste ouverte, même en arrière-plan ; il reprend où il en était à la prochaine ouverture.</p>
        {/if}
        <div class="film-dl-actions">
          {#if t.etat === 'erreur'}<button class="plbls-button" onclick={() => void horsLigne.reessayer(t.id).catch((e) => notify.error(e, 'Nouvel essai impossible'))}>Réessayer</button>{/if}
          {#if pret && fichierPossible}<button class="plbls-button plbls-button--contour" onclick={enregistrer}><Icon name="telecharge" size={16} /> Enregistrer sur l’ordinateur</button>{/if}
          {#if pret}<a class="plbls-button film-btn-rose" href={hrefs.films('offline', t.id)} onclick={() => (ouvert = false)}><Icon name="lecture" size={16} /> Regarder hors ligne</a>{/if}
          <button class="plbls-button plbls-button--contour" onclick={supprimer}><Icon name="corbeille" size={16} /> {pret ? 'Supprimer de l’appareil' : 'Annuler'}</button>
        </div>
      {:else if f}
        {#if f.erreur}
          <p>{f.erreur}</p>
        {:else}
          <p>{f.avancement > 0 ? `Préparation sur le serveur · ${Math.floor(f.avancement * 100)} %` : 'En attente du serveur'}</p>
          <progress class="film-dl-barre" max="100" value={pctFichier ?? 0}></progress>
          <p class="v-note">Qualité {f.quality === 'original' ? 'originale' : f.quality}. Une fois prêt, le fichier s’enregistre dans le dossier de téléchargements de ton navigateur. Garde Estompe ouvert d’ici là.</p>
        {/if}
        <div class="film-dl-actions">
          {#if f.erreur}<button class="plbls-button" onclick={() => void enregistrements.ajouter(f.item, f.quality, f.audio).catch((e) => notify.error(e, 'Nouvel essai impossible'))}>Réessayer</button>{/if}
          <button class="plbls-button plbls-button--contour" onclick={() => { enregistrements.retirer(f.id); ouvert = false }}>{f.erreur ? 'Fermer' : 'Annuler'}</button>
        </div>
      {:else if !detail}
        <Loader />
      {:else}
        {#if fichierPossible}
          <fieldset class="film-dl-qualites">
            <legend>Où ?</legend>
            <label class="film-dl-qualite"><input type="radio" name="film-dl-dest" value="app" bind:group={destination} /> <span class="grow">Dans Estompe, pour regarder hors ligne</span></label>
            <label class="film-dl-qualite"><input type="radio" name="film-dl-dest" value="fichier" bind:group={destination} /> <span class="grow">Sur l’ordinateur, en fichier MP4</span></label>
          </fieldset>
        {/if}
        <fieldset class="film-dl-qualites">
          <legend>Qualité</legend>
          {#each choix as c (c.q)}
            <label class="film-dl-qualite"><input type="radio" name="film-dl-q" value={c.q} bind:group={qualite} /> <span class="grow">{c.label}</span> <span class="v-mono v-mute">≈ {taille(c.octets)}</span></label>
          {/each}
        </fieldset>
        {#if detail.audio.length > 1}
          <label class="film-dl-champ"><span>Audio</span>
            <select class="plbls-select" bind:value={audio}>
              {#each detail.audio as a (a.n)}<option value={a.n}>{trackName(a)}</option>{/each}
            </select>
          </label>
        {/if}
        {#if restants.length && !versFichier}
          <label class="film-dl-saison"><input type="checkbox" bind:checked={tout} /> Aussi les {restants.length} autres épisodes de la saison (piste audio du fichier)</label>
        {/if}
        {#if versFichier}
          <p class="v-note">≈ {taille(total)}. Le serveur prépare d’abord le fichier, puis ton navigateur l’enregistre dans ton dossier de téléchargements. Il t’appartient ensuite : lisible sans Estompe, sans limite de durée.</p>
        {:else}
          <p class="v-note">≈ {taille(total)} sur cet appareil{libre !== null ? `, ${taille(libre)} libres` : ''}. Le serveur prépare d’abord le fichier, puis il se télécharge. Lisible hors ligne pendant 30 jours, renouvelés à chaque connexion.</p>
        {/if}
        {#if !versFichier && libre !== null && total > libre}<div class="plbls-alert plbls-alert--erreur" role="alert"><p class="plbls-alert__corps">Pas assez de place sur cet appareil pour cette qualité.</p></div>{/if}
        <div class="film-dl-actions">
          <button class="plbls-button plbls-button--contour" onclick={() => (ouvert = false)}>Annuler</button>
          <button class="plbls-button" disabled={envoi} onclick={lancer}><Icon name="telecharge" size={16} /> Télécharger</button>
        </div>
      {/if}
    </div>
  </Modal>
{/if}

<style>
  .film-dl { display: flex; flex-direction: column; gap: var(--espace-3); }
  .film-dl-qualites { margin: 0; padding: 0; border: 0; display: flex; flex-direction: column; gap: var(--espace-1); }
  .film-dl-qualites legend, .film-dl-champ > span { font-size: 13px; font-weight: 600; padding: 0; margin-bottom: var(--espace-1); }
  .film-dl-qualite, .film-dl-saison { display: flex; align-items: center; gap: var(--espace-2); min-height: 40px; }
  .film-dl-champ { display: flex; flex-direction: column; gap: var(--espace-1); }
  .film-dl-actions { display: flex; justify-content: flex-end; flex-wrap: wrap; gap: var(--espace-2); }
  .film-dl-barre { width: 100%; }
  .film-dl-mini { display: inline-flex; align-items: center; gap: 4px; }
  .film-dl-mini.fait { color: var(--vert, currentColor); }
  .film-dl-pct { font-size: 11px; }
</style>
