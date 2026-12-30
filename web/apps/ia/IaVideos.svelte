<script lang="ts">
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { onDestroy, untrack } from 'svelte'
  import { Alerte, Bouton, EtatVide, Progression, ctx } from '@plbls/ui-svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { hrefs, router } from '../../socle/lib/route.svelte'
  import { ESPACE_IA, FAMILLES_VIDEO, FORMATS_VIDEO, familleVideo, imagesVideo, taille, tailleFamille, videoConseillee, type FamilleVideo, type VideoGeneree } from './ia'
  import { menu, type Element } from './actions'
  import { ia, texteErreur } from './ia.svelte'
  import { colonne } from './interface.svelte'
  import IaChamp from './IaChamp.svelte'
  import IaChoixModele from './IaChoixModele.svelte'
  import IaErreur from './IaErreur.svelte'
  import IaFenetre from './IaFenetre.svelte'
  import IaPanneau from './IaPanneau.svelte'
  import IaPremier from './IaPremier.svelte'
  import IaTravaux from './IaTravaux.svelte'
  import IaReglagesVideo from './IaReglagesVideo.svelte'

  let { nom }: { nom?: string } = $props()
  const CLE = 'videos'

  const ETAPES: Record<string, string> = { preparation: 'Chargement du modèle', lecture: 'Lecture de la description', generation: 'Génération', decodage: 'Décodage des images', encodage: 'Assemblage de la vidéo' }

  const r = ia.reglagesVideo
  const saisie = $derived(ia.saisie(CLE))
  const source = $derived(saisie.pieces[0] ?? null)
  const pret = $derived(ia.pret('videos'))
  const actif = $derived(ia.modeleVideoActif)
  const famille = $derived(familleVideo(actif))
  const composants = $derived(ia.composantsVideo(actif))
  const manquants = $derived(composants.filter((c) => !c.fichier))
  const video = $derived(ia.video)
  const images = $derived(imagesVideo(r.duree, r.ips))
  let champ = $state<ReturnType<typeof IaChamp>>()
  let choisir = $state(false)
  let urls = $state<Record<string, string>>({})
  let ouverte = $state<VideoGeneree | null>(null)

  $effect(() => {
    for (const v of ia.index.videos) if (!(v.nom in urls)) {
      urls[v.nom] = ''
      void ia.urlMedia(v.nom, v.format).then((u) => (urls[v.nom] = u)).catch(() => {})
    }
  })

  onDestroy(() => {
    colonne.replier()
    Object.values(urls).forEach((u) => u && URL.revokeObjectURL(u))
  })

  $effect(() => {
    if (!nom) return
    untrack(() => {
      ouverte = ia.index.videos.find((v) => v.nom === nom) ?? null
      router.remplacer(hrefs.space(ESPACE_IA, 'videos'))
    })
  })

  $effect(() => {
    if (!saisie.partir || !pret) return
    untrack(() => {
      ia.ecrire(CLE, { partir: false })
      void generer()
    })
  })

  const element = (v: VideoGeneree): Element => ({ genre: 'video', id: v.nom, titre: v.invite, format: v.format })

  const bloque = $derived(!!ia.generation || !famille || !!manquants.length || (famille.depart === 'requise' && !source))

  async function generer() {
    const invite = saisie.texte.trim()
    if (bloque || video || !invite) return
    ia.pannes.videos = ''
    try {
      await ia.creerVideo(invite, source?.contenu ?? null)
    } catch (err) {
      const t = texteErreur(err)
      if (t !== 'annulé') ia.pannes.videos = t
    }
  }

  async function completer() {
    for (const c of manquants) if (!(await ia.telecharger('videos', c.telechargement.depot, c.telechargement.fichier, false))) return
  }

  function fermer() {
    ouverte = null
    champ?.placer()
  }

  const telechargements = (f: FamilleVideo) => [f.modele, ...f.composants.map((c) => c.telechargement)]
  const complete = (f: FamilleVideo) => telechargements(f).every((t) => ia.present(t))
  const nombre = (n: number) => n.toLocaleString('fr-FR', { maximumFractionDigits: 1 })
  const duree = (v: VideoGeneree) => (v.ips ? `${nombre(v.images / v.ips)} s` : `${v.images} images`)

  completerEntete(() => ({ detail: colonne.large ? 'Sur cet appareil : rien n’en sort' : undefined }))
</script>

{#snippet conseilles()}
  <ul class="ia-familles">
    {#each FAMILLES_VIDEO as f (f.nom)}
      <li>
        <div class="grow ia-infos"><strong>{f.nom}</strong><span class="v-note">{f.note}</span></div>
        {#if complete(f)}<span class="v-tag">Téléchargé</span>{:else}<Bouton variante="contour" compact icone="telecharge" disabled={telechargements(f).some((t) => ia.enRoute(t)) || !!ia.preparation?.enCours} onclick={() => void ia.preparer('videos', videoConseillee(f))}>{taille(tailleFamille(f))}</Bouton>{/if}
      </li>
    {/each}
  </ul>
{/snippet}

{#if !pret && choisir && !ia.preparation?.enCours}
  <div class="ia-accueil">
    <Bouton variante="discret" compact icone="gauche" onclick={() => (choisir = false)}>Revenir</Bouton>
    <h2>Choisir un modèle de vidéos</h2>
    {@render conseilles()}
  </div>
{:else if !pret}
  <IaPremier genre="videos" question={saisie.partir ? saisie.texte : ''} pieces={saisie.partir ? saisie.pieces : []} autre={() => (choisir = true)} />
{:else}
  <div class="ia-atelier">
    <section class="ia-centre">
      <div class="ia-galerie-zone" use:garderPlace={ia.places}>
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
              <button class="ia-vignette" aria-label="Ouvrir : {v.invite}" onclick={() => (ouverte = v)} use:ctx={() => menu(element(v))}>
                {#if urls[v.nom]}<video src={urls[v.nom]} muted loop playsinline preload="metadata" onmouseenter={(e) => void e.currentTarget.play().catch(() => {})} onmouseleave={(e) => e.currentTarget.pause()}></video>{/if}
                <span class="ia-duree">{duree(v)}</span>
              </button>
            {/each}
          </div>
        {:else}
          <EtatVide icone="film" titre="Décris une vidéo" texte="Quelques secondes à chaque fois, créées sur cet appareil et gardées chiffrées ici. Compte plusieurs minutes par vidéo." />
        {/if}
      </div>

      <IaChamp bind:this={champ} cle={CLE} mode="video" placeholder={source ? 'Ce qui se passe à partir de cette image, par exemple : la neige tombe' : 'Un loup qui court dans la neige au crépuscule'} label="Description de la vidéo" joindre={!!famille && famille.depart !== 'aucune'} occupe={!!video} desactive={bloque} onenvoyer={generer} onarreter={() => video && ia.annuler(video.id)}>
        {#snippet avant()}
          {#if ia.pannes.videos}<IaErreur brut={ia.pannes.videos} reessayer={generer} />{/if}
          <IaTravaux prefixe="hf-" genre="videos" />
          {#if !famille}<Alerte ton="info">Cette IA ne sait pas créer de vidéos ici. Choisis-en une autre dans les réglages, sous « Modèles conseillés ».</Alerte>
          {:else if manquants.length && !manquants.some((c) => ia.enRoute(c.telechargement))}
            <Alerte ton="info">Il manque {manquants.length > 1 ? `${manquants.length} fichiers` : 'un fichier'} à cette IA pour créer une vidéo.
              {#snippet action()}<Bouton compact onclick={() => void completer()}>Télécharger ({taille(manquants.reduce((n, c) => n + (c.telechargement.fichier.taille ?? 0), 0))})</Bouton>{/snippet}
            </Alerte>
          {:else if famille.depart === 'requise' && !source}<Alerte ton="info">Cette IA anime une photo : joins l’image de départ.</Alerte>{/if}
        {/snippet}
        {#snippet outils()}
          <IaChoixModele options={ia.options(ia.modelesVideo('modele'))} actif={actif} genre="videos" desactive={!!(ia.generation || ia.video)} onchoisir={(f) => { ia.choisirModeleVideo(f); champ?.placer() }} />
          <Bouton variante="contour" compact icone="reglages" class="ia-regler" aria-label="Modèle et réglages" aria-expanded={colonne.ouverte} onclick={() => colonne.regler(!colonne.ouverte)}>Réglages</Bouton>
        {/snippet}
      </IaChamp>
    </section>

    {#if colonne.ouverte}
      <IaPanneau titre="Modèle et réglages" onfermer={() => colonne.regler(false)}>
      <section>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-v-format">Format</label>
          <select id="ia-v-format" class="plbls-input plbls-select" bind:value={r.format}>{#each FORMATS_VIDEO as f, i (f.label)}<option value={i}>{f.label}</option>{/each}</select>
          {#if source}<span class="v-note">L’image de départ est recadrée à ce format.</span>{/if}
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label ia-ligne" for="ia-v-duree"><span>Durée</span><span>{r.duree} s</span></label>
          <input id="ia-v-duree" type="range" min="1" max="10" bind:value={r.duree} />
          <span class="v-note">Plus c’est long, plus il faut de mémoire et de temps. Au-delà de 5 s, la cohérence se perd souvent.</span>
          {#if famille && !famille.rapide}<span class="v-note">Pour aller plus vite : FastWan, dans les modèles conseillés, sur 3 s.</span>{/if}
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-v-negatif">À éviter</label>
          <textarea id="ia-v-negatif" class="plbls-input plbls-textarea" rows="2" bind:value={r.negatif} placeholder="flou, image figée, texte, filigrane"></textarea>
        </div>
      </section>
      <section>
        <h3>Modèles conseillés</h3>
        {@render conseilles()}
      </section>
      <details class="ia-technique">
        <summary>Détails techniques</summary>
        <IaReglagesVideo onerreur={(m) => (ia.pannes.videos = m)} />
        <p class="ia-detail">{images} images à calculer.</p>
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
          <label class="plbls-field__label" for="ia-v-graine">Graine (−1 : aléatoire)</label>
          <input id="ia-v-graine" class="plbls-input" type="number" bind:value={r.graine} />
        </div>
      </details>
      </IaPanneau>
    {/if}
  </div>
{/if}

{#if ouverte}
  {@const v = ouverte}
  <IaFenetre titre="Vidéo" p={element(v)} detail="{ia.nom(v.modele)} · {v.largeur} × {v.hauteur} · {duree(v)} · {new Date(v.date).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })}" onreprendre={() => { ia.ecrire(CLE, { texte: v.invite }); fermer() }} onclose={fermer}>
    {#if urls[v.nom]}<video src={urls[v.nom]} controls autoplay loop muted playsinline></video>{/if}
  </IaFenetre>
{/if}

<style>
  .ia-accueil h2 { margin: 0; font-size: 20px; }
  .ia-accueil { align-items: flex-start; display: flex; flex-direction: column; gap: var(--espace-3); max-width: 640px; width: 100%; box-sizing: border-box; margin: var(--espace-6) auto; padding: 0 var(--espace-4); overflow-y: auto; }
  .ia-familles { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .ia-familles li { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; padding: 8px 0; border-bottom: 1px solid var(--trait); }
  .ia-infos { flex-basis: 200px; display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .ia-galerie-zone { flex: 1; min-height: 0; overflow-y: auto; padding: var(--espace-4); }
  .ia-galerie { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 8px; }
  .ia-vignette { position: relative; aspect-ratio: 16 / 9; padding: 0; border: 0; border-radius: var(--r-s); overflow: hidden; background: var(--papier-2); cursor: pointer; }
  .ia-vignette video { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ia-duree { position: absolute; right: 6px; bottom: 6px; padding: 1px 6px; border-radius: var(--r-xs); background: var(--surface); color: var(--encre); font-size: 12px; }
  .ia-attente { cursor: default; display: flex; flex-direction: column; justify-content: center; gap: 8px; padding: var(--espace-3); box-sizing: border-box; }
  .ia-attente p { margin: 0; font-size: 14px; color: var(--gris); }
</style>
