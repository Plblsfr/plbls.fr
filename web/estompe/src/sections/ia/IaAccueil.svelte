<script lang="ts">
  import { tick } from 'svelte'
  import { Alerte, Bouton, BoutonIcone, Etiquette, Icon, Segments, menuFrom } from '@plbls/ui-svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { ESPACE_IA, nomLisible, productions, type GenreProduction, type Mode, type Piece } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import { atelier } from './atelier.svelte'
  import { lirePiece } from './fichiers'

  let { onmenu }: { onmenu: () => void } = $props()

  const MODES: { valeur: Mode; label: string; section: string; aide: string; texte: string }[] = [
    { valeur: 'discuter', label: 'Discuter', section: 'discussion', aide: 'Pose une question, colle un texte ou joins un fichier…', texte: 'Images, PDF, Word, texte ou code : tout reste sur cet appareil.' },
    { valeur: 'image', label: 'Créer une image', section: 'images', aide: 'Décris l’image : sujet, style, cadrage…', texte: 'Joins jusqu’à 4 images pour les retoucher.' },
    { valeur: 'video', label: 'Créer une vidéo', section: 'videos', aide: 'Décris le plan : action, mouvement de caméra…', texte: 'Joins une image de départ si le modèle en demande une.' },
    { valeur: 'atelier', label: 'Atelier', section: 'atelier', aide: 'Dis ce qu’il faut faire dans le dossier…', texte: 'Le dossier et l’agent se choisissent à l’étape suivante.' },
  ]
  const GENRES: Record<GenreProduction, string> = { discussion: 'Discussion', image: 'Image', video: 'Vidéo', atelier: 'Atelier' }

  const mode = $derived(ia.vues.mode)
  let saisie = $state('')
  let pieces = $state<Piece[]>([])
  let erreur = $state('')
  let champ = $state<HTMLTextAreaElement>()
  let boutonModele = $state<HTMLButtonElement>()

  const disponibles = $derived(MODES.filter((m) => m.valeur === 'discuter' || (m.valeur === 'atelier' ? !!ia.etat?.outils && !!atelier.etat?.disponible : !!ia.etat?.images.disponible)))
  const actuel = $derived(MODES.find((m) => m.valeur === mode) ?? MODES[0])
  const action = $derived(pieces.length ? 'retouche' : 'creation')
  const choixModeles = $derived(mode === 'discuter' ? ia.modeles.filter((m) => m.genre === 'texte' && !m.projecteur) : mode === 'image' ? ia.modelesPour(action) : mode === 'video' ? ia.modelesVideo('modele') : [])
  const modeleActif = $derived(mode === 'discuter' ? (choixModeles.find((m) => m.fichier === ia.index.modele) ?? choixModeles[0])?.fichier ?? '' : mode === 'image' ? ia.modeleActif(action) : mode === 'video' ? ia.modeleVideoActif : '')
  const recents = $derived(productions(ia.index, atelier.index.sessions).slice(0, 6))
  const quand = new Intl.RelativeTimeFormat('fr', { numeric: 'auto' })

  void tick().then(() => champ?.focus())

  function ilYa(date: number) {
    const minutes = Math.round((date - Date.now()) / 60000)
    if (minutes > -60) return quand.format(minutes, 'minute')
    if (minutes > -1440) return quand.format(Math.round(minutes / 60), 'hour')
    return quand.format(Math.round(minutes / 1440), 'day')
  }

  function changer(m: Mode) {
    if (m === 'atelier') pieces = []
    if (m !== 'discuter') pieces = pieces.filter((p) => p.genre === 'image').slice(0, m === 'video' ? 1 : 4)
    void tick().then(() => champ?.focus())
  }

  function choisirModele(fichier: string) {
    if (mode === 'discuter') void ia.enregistrerIndex({ ...ia.index, modele: fichier }).catch((e) => (erreur = texteErreur(e)))
    else if (mode === 'image') ia.choisirModeleImage(action, fichier)
    else ia.choisirModeleVideo(fichier)
  }

  function ouvrirModeles() {
    if (boutonModele) menuFrom(boutonModele, choixModeles.map((m) => ({ label: nomLisible(m.fichier), checked: m.fichier === modeleActif, run: () => choisirModele(m.fichier) })), true)
  }

  async function ajouter(fichiers: FileList | File[] | null | undefined) {
    erreur = ''
    try {
      for (const f of fichiers ?? []) {
        const p = await lirePiece(f)
        if (mode !== 'discuter' && p.genre !== 'image') throw new Error(`« ${f.name} » n’est pas une image`)
        pieces = mode === 'video' ? [p] : mode === 'image' ? [...pieces, p].slice(-4) : [...pieces, p]
      }
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  function envoyer() {
    const texte = saisie.trim()
    if (!texte && !pieces.length) return
    ia.brouillon = { mode, texte, pieces }
    router.go(hrefs.space(ESPACE_IA, actuel.section))
  }

  function clavier(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault()
      envoyer()
    }
  }
</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t ia-titre"><h1 class="v-ell">IA locale</h1><Etiquette icone="cadenas" titre="Rien ne quitte cet appareil">sur cet appareil</Etiquette></div>
</header>

<div class="ia-comptoir" use:garderPlace={ia.places}>
  <h2 class="ia-question">Qu’est-ce qu’on fait ?</h2>
  {#if disponibles.length > 1}<Segments label="Type de demande" apparence="puces" bind:valeur={ia.vues.mode} options={disponibles.map((m) => ({ valeur: m.valeur, label: m.label }))} onchange={changer} />{/if}
  <form class="ia-saisie" onsubmit={(e) => { e.preventDefault(); envoyer() }} ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); if (mode !== 'atelier') void ajouter(e.dataTransfer?.files) }}>
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    <div class="ia-boite">
      {#if pieces.length}
        <ul class="ia-pieces">
          {#each pieces as p, i (i)}
            <li class="v-chip">{#if p.genre === 'image'}<img src={p.contenu} alt="" />{:else}<Icon name="file" size={14} />{/if}<span class="v-ell">{p.nom}</span><BoutonIcone icone="x" taille="sm" label="Retirer {p.nom}" onclick={() => (pieces = pieces.filter((_, j) => j !== i))} /></li>
          {/each}
        </ul>
      {/if}
      <textarea rows="3" placeholder={actuel.aide} aria-label="Demande" bind:value={saisie} bind:this={champ} onkeydown={clavier} onpaste={(e) => { const f = [...(e.clipboardData?.files ?? [])]; if (f.length && mode !== 'atelier') { e.preventDefault(); void ajouter(f) } }}></textarea>
      <div class="ia-saisie-ligne">
        {#if mode !== 'atelier'}
          <label class="v-ib ia-joindre" title="Joindre des fichiers">
            <Icon name="trombone" size={18} /><span class="plbls-sr-only">Joindre des fichiers</span>
            <input type="file" multiple={mode !== 'video'} accept={mode === 'discuter' ? undefined : 'image/*'} hidden onchange={(e) => { void ajouter(e.currentTarget.files); e.currentTarget.value = '' }} />
          </label>
        {/if}
        {#if modeleActif}<Bouton variante="contour" compact icone="etincelle" bind:element={boutonModele} onclick={ouvrirModeles} title="Modèle : {nomLisible(modeleActif)}"><span class="ia-modele">{nomLisible(modeleActif)}</span><Icon name="chevron" size={14} /></Bouton>{/if}
        <span class="grow v-note">{actuel.texte}</span>
        <BoutonIcone type="submit" icone="envoi" label="Envoyer" class="ia-envoi" disabled={!saisie.trim() && !pieces.length} />
      </div>
    </div>
  </form>

  {#if recents.length}
    <section class="ia-recents" aria-labelledby="ia-reprendre">
      <div class="ia-ligne"><h2 id="ia-reprendre">Reprendre</h2><a href={hrefs.space(ESPACE_IA, 'bibliotheque')}>Tout voir</a></div>
      <ul>
        {#each recents as r (r.cle)}
          <li><a href={hrefs.space(ESPACE_IA, r.section)}><span class="v-note">{GENRES[r.genre]} · {ilYa(r.date)}</span><span class="ia-recent-titre">{r.titre}</span></a></li>
        {/each}
      </ul>
    </section>
  {/if}
</div>

<style>
  .ia-titre { display: flex; align-items: center; gap: var(--espace-3); min-width: 0; }
  .ia-comptoir { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--espace-4); width: 100%; max-width: calc(760px + 2 * var(--espace-4)); margin: 0 auto; box-sizing: border-box; padding: clamp(var(--espace-4), 8vh, 72px) var(--espace-4) var(--espace-6); }
  .ia-question { margin: 0; font-family: var(--f-titre); font-size: clamp(30px, 4vw, 44px); line-height: 1.05; letter-spacing: -0.02em; }
  .ia-comptoir form.ia-saisie { padding: 0; margin: 0; max-width: none; }
  .ia-comptoir div.ia-boite { border-radius: var(--r-xl); box-shadow: var(--o2); padding: 12px; }
  .ia-comptoir .ia-saisie textarea { min-height: 72px; font-size: 16px; }
  .ia-modele { display: inline-block; max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; vertical-align: bottom; }
  .ia-recents { display: flex; flex-direction: column; gap: 10px; margin-top: var(--espace-4); }
  .ia-recents h2 { margin: 0; font-size: 13px; font-weight: 600; color: var(--gris); }
  .ia-recents a { font-size: 13px; }
  .ia-recents ul { margin: 0; padding: 0; list-style: none; display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 10px; }
  .ia-recents li a { display: flex; flex-direction: column; gap: 6px; height: 100%; box-sizing: border-box; padding: 12px 14px; border: 1px solid var(--trait); border-radius: var(--r-l); background: var(--surface); color: var(--encre); text-decoration: none; }
  .ia-recents li a:hover { border-color: var(--trait-fort); }
  .ia-recent-titre { font-size: 14.5px; font-weight: 600; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
</style>
