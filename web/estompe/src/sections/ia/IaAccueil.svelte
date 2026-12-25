<script lang="ts">
  import { Alerte, Segments } from '@plbls/ui-svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { platform } from '../../lib/platform'
  import { hrefs, router } from '../../lib/route.svelte'
  import { AIDE_ATELIER, ESPACE_IA, SANS_IMAGES, projecteurPar, productions, trierPieces, type GenreProduction, type Mode } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import { atelier } from './atelier.svelte'
  import IaChamp from './IaChamp.svelte'
  import IaChoixModele from './IaChoixModele.svelte'
  import IaPhotoNonLue from './IaPhotoNonLue.svelte'
  import IaTravaux from './IaTravaux.svelte'
  import IaVignette from './IaVignette.svelte'

  const CLE = 'accueil'
  const MODES: { valeur: Mode; label: string; section: string; aide: string; texte: string }[] = [
    { valeur: 'discuter', label: 'Discuter', section: 'discussion', aide: 'Pose une question, colle un texte ou joins un fichier…', texte: 'Photos, PDF, Word, texte ou code : tout reste sur cet appareil.' },
    { valeur: 'image', label: 'Créer une image', section: 'images', aide: 'Décris l’image : sujet, style, cadrage…', texte: 'Joins jusqu’à 4 images pour les modifier.' },
    { valeur: 'video', label: 'Créer une vidéo', section: 'videos', aide: 'Décris le plan : action, mouvement de caméra…', texte: 'Joins une photo pour l’animer.' },
    { valeur: 'atelier', label: 'Atelier', section: 'atelier', aide: 'Dis ce qu’il faut faire dans le dossier…', texte: AIDE_ATELIER },
  ]
  const GENRES: Record<GenreProduction, string> = { discussion: 'Discussion', image: 'Image', video: 'Vidéo', atelier: 'Atelier' }

  const mode = $derived(ia.vues.mode)
  const saisie = $derived(ia.saisie(CLE))
  let erreur = $state('')
  let champ = $state<ReturnType<typeof IaChamp>>()

  const disponibles = $derived(MODES.filter((m) => m.valeur === 'discuter' || (m.valeur === 'atelier' ? !!ia.etat?.outils && !!atelier.etat?.disponible : !!ia.etat?.images.disponible)))
  const actuel = $derived(MODES.find((m) => m.valeur === mode) ?? MODES[0])
  const action = $derived(saisie.pieces.length ? 'retouche' : 'creation')
  const genre = $derived(mode === 'image' ? 'images' : mode === 'video' ? 'videos' : 'texte')
  const choixModeles = $derived(mode === 'discuter' ? ia.modelesTexte : mode === 'image' ? ia.modelesPour(action) : mode === 'video' ? ia.modelesVideo('modele') : [])
  const modeleActif = $derived(mode === 'discuter' ? ia.modeleTexteActif : mode === 'image' ? ia.modeleActif(action) : mode === 'video' ? ia.modeleVideoActif : '')
  const photoNonLue = $derived(mode === 'discuter' && !!modeleActif && saisie.pieces.some((p) => p.genre === 'image') && !projecteurPar(modeleActif, ia.modeles))
  const recents = $derived(productions(ia.index, atelier.index.sessions).slice(0, 6))
  const quand = new Intl.RelativeTimeFormat('fr', { numeric: 'auto' })

  function ilYa(date: number) {
    const minutes = Math.round((date - Date.now()) / 60000)
    if (minutes > -60) return quand.format(minutes, 'minute')
    if (minutes > -1440) return quand.format(Math.round(minutes / 60), 'hour')
    return quand.format(Math.round(minutes / 1440), 'day')
  }

  function changer(m: Mode) {
    ia.ecrire(CLE, trierPieces(m, saisie.pieces, saisie.aCote))
    champ?.placer()
  }

  function choisirModele(fichier: string) {
    if (mode === 'discuter') void ia.enregistrerIndex({ ...ia.index, modele: fichier }).catch((e) => (erreur = texteErreur(e)))
    else if (mode === 'image') ia.choisirModeleImage(action, fichier)
    else ia.choisirModeleVideo(fichier)
  }

  function envoyer() {
    if (photoNonLue) return
    ia.ecrire(mode === 'discuter' ? 'nouvelle' : actuel.section, { texte: saisie.texte.trim(), pieces: saisie.pieces, partir: mode !== 'atelier' })
    ia.ecrire(CLE, { texte: '', pieces: [], partir: false })
    router.go(hrefs.space(ESPACE_IA, actuel.section))
  }

  completerEntete(() => ({ detail: 'Sur cet appareil : rien n’en sort' }))
</script>

<div class="ia-comptoir" use:garderPlace={ia.places}>
  <h2 class="ia-question">Qu’est-ce qu’on fait ?</h2>
  {#if disponibles.length > 1}<Segments label="Type de demande" apparence="puces" bind:valeur={ia.vues.mode} options={disponibles.map((m) => ({ valeur: m.valeur, label: m.label }))} onchange={changer} />{/if}
  {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
  <IaChamp bind:this={champ} cle={CLE} {mode} placeholder={actuel.aide} label="Demande" lignes={3} curseur joindre={mode !== 'atelier'} desactive={photoNonLue} onenvoyer={envoyer}>
    {#snippet outils()}
      {#if mode !== 'atelier' && choixModeles.length}<IaChoixModele options={ia.options(choixModeles)} actif={modeleActif} {genre} onchoisir={choisirModele} />{/if}
      <span class="ia-aide v-note">{actuel.texte}</span>
    {/snippet}
  </IaChamp>
  {#if photoNonLue}<IaPhotoNonLue onchoisir={choisirModele} />{/if}
  {#if mode === 'atelier'}<p class="ia-note-etroite v-note">{AIDE_ATELIER}</p>{/if}
  {#if ia.etat?.images.disponible === false && platform.id() === 'android'}<p class="v-note">{SANS_IMAGES}</p>{/if}
  <IaTravaux prefixe="hf-" />

  {#if recents.length}
    <section class="ia-recents" aria-labelledby="ia-reprendre">
      <div class="ia-ligne"><h2 id="ia-reprendre">Reprendre</h2><a href={hrefs.space(ESPACE_IA, 'bibliotheque')}>Tout voir</a></div>
      <ul>
        {#each recents as r (r.cle)}
          <li><a href={hrefs.space(ESPACE_IA, r.section)}>{#if r.genre === 'image' || r.genre === 'video'}<IaVignette p={r} />{/if}<span class="ia-recent-dit"><span class="v-note">{GENRES[r.genre]} · {ilYa(r.date)}</span><span class="ia-recent-titre">{r.titre}</span></span></a></li>
        {/each}
      </ul>
    </section>
  {/if}
</div>

<style>
  .ia-comptoir { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--espace-4); width: 100%; max-width: calc(760px + 2 * var(--espace-4)); margin: 0 auto; box-sizing: border-box; padding: clamp(var(--espace-4), 8vh, 72px) var(--espace-4) var(--espace-6); }
  .ia-comptoir > :global(*) { flex: none; }
  .ia-comptoir > p { margin: 0; }
  .ia-comptoir :global(form.ia-saisie) { padding: 0; margin: 0; max-width: none; }
  .ia-comptoir :global(div.ia-boite) { border-radius: var(--r-xl); box-shadow: var(--o2); padding: 12px; }
  .ia-comptoir :global(.ia-saisie textarea) { min-height: 72px; font-size: 16px; }
  .ia-aide { flex: 1 1 0; min-width: 0; align-self: center; }
  .ia-note-etroite { display: none; }
  .ia-recents { display: flex; flex-direction: column; gap: 10px; margin-top: var(--espace-4); }
  .ia-recents h2 { margin: 0; font-size: 14px; font-weight: 600; color: var(--gris); }
  .ia-recents .ia-ligne { align-items: center; }
  .ia-recents .ia-ligne a { display: inline-flex; align-items: center; min-height: var(--cible); font-size: 14px; }
  .ia-recents ul { margin: 0; padding: 0; list-style: none; display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 10px; }
  .ia-recents li a { display: flex; align-items: center; gap: 10px; height: 100%; box-sizing: border-box; padding: 12px 14px; border: 1px solid var(--trait); border-radius: var(--r-l); background: var(--surface); color: var(--encre); text-decoration: none; }
  .ia-recents li a:hover { border-color: var(--trait-fort); }
  .ia-recent-dit { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .ia-recent-titre { font-size: 14.5px; font-weight: 600; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  @media (max-width: 620px) {
    .ia-aide { display: none; }
    .ia-note-etroite { display: block; }
  }
</style>
