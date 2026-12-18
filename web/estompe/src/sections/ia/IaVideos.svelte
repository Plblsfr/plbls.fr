<script lang="ts">
  import { onDestroy } from 'svelte'
  import { Alerte, Bouton, BoutonIcone, Etiquette, EtatVide, Icon, Modal, Progression, confirmer, ctx } from '@plbls/ui-svelte'
  import { FAMILLES_VIDEO, FORMATS_VIDEO, familleVideo, imagesVideo, nomLisible, quantification, taille, tailleFamille, type FamilleVideo, type Piece, type Telechargement, type VideoGeneree } from './ia'
  import { lirePiece } from './fichiers'
  import { ia, texteErreur } from './ia.svelte'
  import IaMoteur from './IaMoteur.svelte'
  import IaTravaux from './IaTravaux.svelte'

  let { onmenu }: { onmenu: () => void } = $props()

  const ETAPES: Record<string, string> = { preparation: 'Chargement du modèle', lecture: 'Lecture de la description', generation: 'Génération', decodage: 'Décodage des images', encodage: 'Assemblage de la vidéo' }

  const r = ia.reglagesVideo
  const modeles = $derived(ia.modelesVideo('modele'))
  const actif = $derived(ia.modeleVideoActif)
  const famille = $derived(familleVideo(actif))
  const local = $derived(modeles.find((m) => m.fichier === actif))
  const composants = $derived(ia.composantsVideo(actif))
  const manquants = $derived(composants.filter((c) => !c.fichier))
  const video = $derived(ia.video)
  const images = $derived(imagesVideo(r.duree, r.ips))
  let invite = $state('')
  let source = $state<Piece | null>(null)
  let panneau = $state(false)
  let erreur = $state('')
  let urls = $state<Record<string, string>>({})
  let ouverte = $state<VideoGeneree | null>(null)

  $effect(() => {
    for (const v of ia.index.videos) if (!(v.nom in urls)) {
      urls[v.nom] = ''
      void ia.urlMedia(v.nom, v.format).then((u) => (urls[v.nom] = u)).catch(() => {})
    }
  })

  onDestroy(() => Object.values(urls).forEach((u) => u && URL.revokeObjectURL(u)))

  const bloque = $derived(!invite.trim() || !!video || !!ia.generation || !famille || !!manquants.length || (famille.depart === 'requise' && !source))

  async function generer() {
    if (bloque) return
    erreur = ''
    try {
      await ia.creerVideo(invite.trim(), source?.contenu ?? null)
    } catch (err) {
      const t = texteErreur(err)
      if (t !== 'annulé') erreur = t
    }
  }

  async function joindre(fichiers: FileList | File[] | null | undefined) {
    const f = fichiers?.[0]
    if (!f) return
    erreur = ''
    try {
      const p = await lirePiece(f)
      if (p.genre !== 'image') throw new Error(`« ${f.name} » n’est pas une image`)
      source = p
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  function clavier(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault()
      void generer()
    }
  }

  async function supprimer(v: VideoGeneree) {
    if (!(await confirmer({ titre: 'Supprimer la vidéo', message: 'Supprimer définitivement cette vidéo ?', action: 'Supprimer', destructif: true }))) return
    ouverte = null
    await ia.supprimerVideo(v.nom).catch((e) => (erreur = texteErreur(e)))
  }

  const enCours = (t: Telechargement) => ia.travaux.some((x) => x.libelle === t.fichier.chemin.split('/').pop())
  const telecharger = (f: FamilleVideo) => ia.telechargerFamilleVideo(f).catch((e) => (erreur = texteErreur(e)))
  const complete = (f: FamilleVideo) => [f.modele, ...f.composants.map((c) => c.telechargement)].every((t) => ia.presentVideo(t))
  const nombre = (n: number) => n.toLocaleString('fr-FR', { maximumFractionDigits: 1 })
  const duree = (v: VideoGeneree) => (v.ips ? `${nombre(v.images / v.ips)} s` : `${v.images} images`)
</script>

{#snippet conseilles()}
  <ul class="ia-familles">
    {#each FAMILLES_VIDEO as f (f.nom)}
      <li>
        <div class="grow ia-infos"><strong>{f.nom}</strong><span class="v-note">{f.note}</span></div>
        {#if complete(f)}<span class="v-tag">Téléchargé</span>{:else}<Bouton variante="contour" compact icone="telecharge" disabled={[f.modele, ...f.composants.map((c) => c.telechargement)].some(enCours)} onclick={() => telecharger(f)}>{taille(tailleFamille(f))}</Bouton>{/if}
      </li>
    {/each}
  </ul>
{/snippet}

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t ia-titre"><h1 class="v-ell">Vidéos</h1><Etiquette icone="cadenas" titre="Rien ne quitte cet appareil">sur cet appareil</Etiquette></div>
  <div class="main-head-actions">
    <BoutonIcone icone="panneau" label="Modèle et réglages" class="ia-bascule" actif={panneau} onclick={() => (panneau = !panneau)} disabled={!modeles.length} />
  </div>
</header>

{#if !ia.etat?.images.installe}
  <IaMoteur genre="images" />
{:else if !modeles.length}
  <div class="ia-accueil">
    <EtatVide icone="film" titre="Aucun modèle de vidéos">Choisis un modèle conseillé : il est téléchargé depuis Hugging Face avec ses composants, puis tout tourne sur cet appareil. Commence par FastWan, le plus rapide.</EtatVide>
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    <IaTravaux prefixe="hf-" />
    {@render conseilles()}
  </div>
{:else}
  <div class="ia-atelier">
    <section class="ia-centre">
      <div class="ia-galerie-zone">
        {#if video || ia.index.videos.length}
          <div class="ia-galerie" aria-label="Vidéos générées">
            {#if video}
              <div class="ia-vignette ia-attente" role="status">
                <Progression label={ETAPES[video.etape] ?? 'Génération'} valeur={video.part} max={1} indetermine={video.etape !== 'generation' || video.part === 0} />
                <span class="v-note">{ETAPES[video.etape] ?? 'Génération'}{video.etape === 'generation' && video.part ? ` : ${Math.round(video.part * 100)} %` : '…'}</span>
                <p class="v-ell">{video.invite}</p>
              </div>
            {/if}
            {#each ia.index.videos as v (v.nom)}
              <button class="ia-vignette" onclick={() => (ouverte = v)} title={v.invite} use:ctx={() => [{ label: 'Supprimer la vidéo', danger: true, run: () => void supprimer(v) }]}>
                {#if urls[v.nom]}<video src={urls[v.nom]} muted loop playsinline preload="metadata" onmouseenter={(e) => void e.currentTarget.play().catch(() => {})} onmouseleave={(e) => e.currentTarget.pause()}></video>{/if}
                <span class="ia-duree">{duree(v)}</span>
              </button>
            {/each}
          </div>
        {:else}
          <EtatVide icone="film" titre="Décris une vidéo" texte="Quelques secondes par génération, calculées sur cet appareil et gardées chiffrées ici. Compte plusieurs minutes par clip ; le premier lancement charge aussi le modèle en mémoire." />
        {/if}
      </div>

      <form class="ia-saisie" onsubmit={(e) => { e.preventDefault(); void generer() }} ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); void joindre(e.dataTransfer?.files) }}>
        {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
        {#if !famille}<Alerte ton="info">Ce modèle n’est pas reconnu. Choisis un modèle Wan 2.2 dans le panneau des réglages.</Alerte>
        {:else if manquants.length}<Alerte ton="info">{famille.nom} a besoin de : {manquants.map((c) => c.telechargement.libelle).join(', ')}. Télécharge-les dans le panneau des réglages.</Alerte>
        {:else if famille.depart === 'requise' && !source}<Alerte ton="info">{famille.nom} anime une image : joins l’image de départ.</Alerte>{/if}
        <div class="ia-boite">
          {#if source}
            <ul class="ia-pieces"><li class="v-chip"><img src={source.contenu} alt="" /><span class="v-ell">{source.nom}</span><BoutonIcone icone="x" taille="sm" label="Retirer {source.nom}" onclick={() => (source = null)} /></li></ul>
          {/if}
          <div class="ia-saisie-ligne">
            {#if famille && famille.depart !== 'aucune'}
              <label class="v-ib ia-joindre" title="Joindre l’image de départ">
                <Icon name="trombone" size={18} /><span class="plbls-sr-only">Joindre l’image de départ</span>
                <input type="file" accept="image/*" hidden onchange={(e) => { void joindre(e.currentTarget.files); e.currentTarget.value = '' }} />
              </label>
            {/if}
            <textarea class="grow" rows="1" placeholder={source ? 'Ce qui se passe à partir de cette image, par exemple : la caméra avance lentement, la neige tombe' : 'Un loup qui court dans la neige au crépuscule, travelling latéral (Maj+Entrée : nouvelle ligne)'} aria-label="Description de la vidéo" bind:value={invite} onkeydown={clavier} onpaste={(e) => { const f = [...(e.clipboardData?.files ?? [])]; if (f.length && famille?.depart !== 'aucune') { e.preventDefault(); void joindre(f) } }}></textarea>
            {#if video}
              <BoutonIcone icone="pause" label="Arrêter" class="ia-envoi" onclick={() => video && ia.annuler(video.id)} />
            {:else}
              <BoutonIcone type="submit" icone="envoi" label="Générer" class="ia-envoi" disabled={bloque} />
            {/if}
          </div>
        </div>
      </form>
    </section>

    <aside class="ia-panneau" class:ouvert={panneau} aria-label="Modèle et réglages">
      <div class="ia-ligne"><h2 class="ia-sous-titre">Réglages</h2><BoutonIcone icone="x" taille="sm" label="Fermer le panneau" class="ia-fermer" onclick={() => (panneau = false)} /></div>
      <section>
        <h2>Modèle</h2>
        <select class="plbls-input plbls-select" aria-label="Modèle de vidéos" value={actif} onchange={(e) => ia.choisirModeleVideo(e.currentTarget.value)} disabled={!!video}>
          {#each modeles as m (m.fichier)}<option value={m.fichier}>{nomLisible(m.fichier)}</option>{/each}
        </select>
        <p class="ia-detail">{[famille?.nom ?? 'Non reconnu', quantification(actif), local ? taille(local.taille) : null].filter(Boolean).join(' · ')}</p>
        {#each composants as c (c.role)}
          <div class="ia-ligne ia-composant">
            <span><Icon name={c.fichier ? 'check' : 'x'} size={14} /> {c.telechargement.libelle}</span>
            {#if !c.fichier}<Bouton variante="contour" compact icone="telecharge" disabled={enCours(c.telechargement)} onclick={() => ia.telecharger('videos', c.telechargement.depot, c.telechargement.fichier).catch((e) => (erreur = texteErreur(e)))}>{taille(c.telechargement.fichier.taille)}</Bouton>{/if}
          </div>
        {/each}
      </section>
      <IaTravaux prefixe="hf-" />
      <section>
        <h2>Vidéo</h2>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-v-format">Format</label>
          <select id="ia-v-format" class="plbls-input plbls-select" bind:value={r.format}>{#each FORMATS_VIDEO as f, i (f.label)}<option value={i}>{f.label}</option>{/each}</select>
          {#if source}<span class="v-note">L’image de départ est recadrée à ce format.</span>{/if}
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label ia-ligne" for="ia-v-duree"><span>Durée</span><span>{r.duree} s · {images} images</span></label>
          <input id="ia-v-duree" type="range" min="1" max="10" bind:value={r.duree} />
          <span class="v-note">Plus c’est long, plus il faut de mémoire et de temps. Au-delà de 5 s, la cohérence se perd souvent.</span>
          {#if famille && !famille.rapide}<span class="v-note">Pour aller plus vite : FastWan (3 étapes) dans les modèles conseillés, en 832 × 480 sur 3 s. Le temps croît avec la taille de l’image, le nombre d’images et les étapes.</span>{/if}
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-v-ips">Images par seconde</label>
          <select id="ia-v-ips" class="plbls-input plbls-select" bind:value={r.ips}>{#each [16, 24] as n (n)}<option value={n}>{n}</option>{/each}</select>
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label ia-ligne" for="ia-v-etapes"><span>Étapes</span><span>{r.etapes}</span></label>
          <input id="ia-v-etapes" type="range" min="1" max="50" bind:value={r.etapes} />
          {#if famille?.rapide && r.etapes !== famille.rapide.sigmas.length - 1}<span class="v-note">Hors des {famille.rapide.sigmas.length - 1} étapes prévues, le préréglage rapide de {famille.nom} est ignoré.</span>{/if}
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label ia-ligne" for="ia-v-guidage"><span>Guidage</span><span>{nombre(r.guidage)}</span></label>
          <input id="ia-v-guidage" type="range" min="1" max="10" step="0.5" bind:value={r.guidage} />
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label ia-ligne" for="ia-v-decalage"><span>Décalage du flux</span><span>{nombre(r.decalage)}</span></label>
          <input id="ia-v-decalage" type="range" min="1" max="12" step="0.5" bind:value={r.decalage} />
          {#if famille}<span class="v-note">Par défaut pour {famille.nom} : {famille.reglages.etapes} étapes, guidage {nombre(famille.reglages.guidage)}, décalage {nombre(famille.reglages.decalage)}, {famille.reglages.ips} images/s.</span>{/if}
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-v-negatif">À éviter</label>
          <textarea id="ia-v-negatif" class="plbls-input plbls-textarea" rows="2" bind:value={r.negatif} placeholder="flou, image figée, texte, filigrane"></textarea>
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-v-graine">Graine (−1 : aléatoire)</label>
          <input id="ia-v-graine" class="plbls-input" type="number" bind:value={r.graine} />
        </div>
      </section>
      <section>
        <h2>Modèles conseillés</h2>
        {@render conseilles()}
      </section>
    </aside>
  </div>
{/if}

{#if ouverte}
  <Modal title="Vidéo" onclose={() => (ouverte = null)}>
    <figure class="ia-grande">
      {#if urls[ouverte.nom]}<video src={urls[ouverte.nom]} controls autoplay loop muted playsinline></video>{/if}
      <figcaption><p>{ouverte.invite}</p><span class="v-note">{nomLisible(ouverte.modele)} · {ouverte.largeur} × {ouverte.hauteur} · {duree(ouverte)} à {ouverte.ips} images/s · {new Date(ouverte.date).toLocaleString('fr-FR')}</span></figcaption>
    </figure>
    {#snippet pied()}
      <Bouton variante="contour" danger icone="corbeille" onclick={() => ouverte && supprimer(ouverte)}>Supprimer</Bouton>
      <Bouton variante="contour" onclick={() => { invite = ouverte?.invite ?? invite; ouverte = null }}>Réutiliser la description</Bouton>
    {/snippet}
  </Modal>
{/if}

<style>
  .ia-sous-titre { margin: 0; font-size: 12px; font-weight: 600; color: var(--gris); }
  .ia-titre { display: flex; align-items: center; gap: var(--espace-3); min-width: 0; }
  .ia-accueil { display: flex; flex-direction: column; gap: var(--espace-3); max-width: 640px; width: 100%; box-sizing: border-box; margin: var(--espace-6) auto; padding: 0 var(--espace-4); overflow-y: auto; }
  .ia-familles { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .ia-familles li { display: flex; align-items: center; gap: 10px; padding: 8px 0; border-bottom: 1px solid var(--trait); }
  .ia-infos { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .ia-composant span { display: inline-flex; align-items: center; gap: 6px; color: inherit; }
  .ia-galerie-zone { flex: 1; min-height: 0; overflow-y: auto; padding: var(--espace-4); }
  .ia-galerie { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 8px; }
  .ia-vignette { position: relative; aspect-ratio: 16 / 9; padding: 0; border: 0; border-radius: var(--r-s); overflow: hidden; background: var(--papier-2); cursor: pointer; }
  .ia-vignette video { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ia-duree { position: absolute; right: 6px; bottom: 6px; padding: 1px 6px; border-radius: var(--r-xs); background: var(--surface); color: var(--encre); font-size: 12px; }
  .ia-attente { cursor: default; display: flex; flex-direction: column; justify-content: center; gap: 8px; padding: var(--espace-3); box-sizing: border-box; }
  .ia-attente p { margin: 0; font-size: 13px; color: var(--gris); }
  .ia-grande { margin: 0; display: flex; flex-direction: column; gap: 8px; }
  :global(plbls-modal:has(.ia-grande) .plbls-modal) { max-width: 900px; }
  .ia-grande video { max-width: 100%; max-height: 60dvh; align-self: center; border-radius: var(--r-s); background: #000; }
  .ia-grande p { margin: 0; }
</style>
