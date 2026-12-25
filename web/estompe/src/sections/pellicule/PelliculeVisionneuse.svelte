<script lang="ts">
  import { Attente, Bouton, BoutonIcone, Icon, fermableParRetour, menuFrom, octets, pieger, type MenuItem } from '@plbls/ui-svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import { hrefs } from '../../lib/route.svelte'
  import { messageOf, notify } from '../../lib/ui'
  import { message, pelliculeApi, precharger, source, type AnalyseVue, type Media } from './api'
  import Editeur from './editeur/Editeur.svelte'
  import PelliculeGestes, { type Geste } from './PelliculeGestes.svelte'
  import PelliculeImage from './PelliculeImage.svelte'
  import { pellicule } from './pellicule.svelte'
  import { nettoyer, tournerCadre } from './retouche'
  import { quand } from './vues'

  let { medias, id, onaller, onclose, onalbum, ondelete, onrestore }: {
    medias: Media[]
    id: string
    onaller: (id: string) => void
    onclose: () => void
    onalbum: (m: Media, el: HTMLElement) => void
    ondelete: (m: Media) => void
    onrestore: (m: Media) => void
  } = $props()

  let dernier = $state<Media | null>(null)
  const i = $derived(medias.findIndex((m) => m.id === id))
  const media = $derived(i >= 0 ? medias[i] : dernier)
  $effect(() => { if (i >= 0) dernier = medias[i] })
  const aMoi = $derived(!!media && pellicule.aMoi(media))
  let infos = $state(false)
  let video = $state('')
  let erreurVideo = $state('')
  let telechargement = $state(false)
  let retouche = $state(false)
  let albumBouton = $state<HTMLButtonElement>()
  let analyse = $state<AnalyseVue | null>(null)
  let glisse = $state(0)
  let depart: { x: number; y: number; id: number } | null = null
  const telephone = new MediaQuery('max-width: 720px')
  let boutonPlus = $state<HTMLButtonElement>()
  const retouchable = $derived(!!media && media.kind === 'photo' && !!(media.preview || media.thumbnail))

  $effect(() => {
    analyse = null
    const m = media
    if (!infos || !m || m.deleted_at) return
    let fini = false
    pelliculeApi.analyse(m.id).then((a) => { if (!fini) analyse = a }, () => {})
    return () => { fini = true }
  })

  const appuyer = (e: PointerEvent) => {
    if (e.pointerType === 'mouse' || depart) return
    depart = { x: e.clientX, y: e.clientY, id: e.pointerId }
  }
  const glisser = (e: PointerEvent) => {
    if (!depart || e.pointerId !== depart.id) return
    const dx = e.clientX - depart.x
    if (Math.abs(dx) > Math.abs(e.clientY - depart.y)) glisse = (i === 0 && dx > 0) || (i === medias.length - 1 && dx < 0) ? dx / 4 : dx
  }
  const lacher = (e: PointerEvent) => {
    if (!depart || e.pointerId !== depart.id) return
    const dx = glisse
    depart = null
    glisse = 0
    if (dx < -60) aller(1)
    else if (dx > 60) aller(-1)
  }

  $effect(() => fermableParRetour(onclose))
  $effect(() => { if (infos) return fermableParRetour(() => (infos = false)) })

  $effect(() => { if (i >= 0) for (const d of [1, -1, 2]) precharger(medias[i + d]) })

  $effect(() => {
    if (i >= 0 || !dernier) return
    const j = medias.findIndex((m) => m.taken_at < dernier!.taken_at)
    const suivant = medias[j < 0 ? medias.length - 1 : j]
    if (suivant) onaller(suivant.id)
    else onclose()
  })

  $effect(() => {
    video = ''
    const m = media
    if (!m || m.kind !== 'video' || !m.playable) return
    erreurVideo = ''
    void lireVideo()
  })

  async function lireVideo() {
    const m = media
    if (!m) return
    try {
      const u = await source(m.id, 'video')
      if (media?.id === m.id) video = u
    } catch (e) {
      if (media?.id === m.id) erreurVideo = messageOf(e, 'La vidéo ne se charge pas.')
    }
  }

  const aller = (d: number) => { const m = medias[i + d]; if (m) onaller(m.id) }
  const agir = (p: Promise<unknown>) => p.catch((e) => notify.fail(message(e, e instanceof Error ? e.message : 'Action impossible.')))
  const tourner = (m: Media) => agir(pellicule.modifier(m, { rotation: (m.rotation + 90) % 360, ...(m.edits?.crop && !m.rendered ? { edits: nettoyer({ ...m.edits, crop: tournerCadre(m.edits.crop) }) } : {}) }))

  async function telecharger(m: Media) {
    telechargement = true
    try {
      const f = await pelliculeApi.original(m)
      const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(f.blob), download: f.nom })
      a.click()
      setTimeout(() => URL.revokeObjectURL(a.href), 60_000)
    } catch (e) { notify.error(e, 'Téléchargement impossible.') } finally { telechargement = false }
  }

  const favori = (m: Media) => agir(pellicule.modifier(m, { favorite: !m.favorite }))
  const archiver = (m: Media) => agir(pellicule.archiver([m], !m.archived))

  const gestes = $derived.by((): Geste[] => {
    const m = media
    if (!m) return []
    if (m.deleted_at) return [{ icone: 'retablis', nom: 'Restaurer', run: () => onrestore(m) }]
    if (!aMoi) return [{ icone: 'telecharge', nom: 'Télécharger', off: telechargement, run: () => void telecharger(m) }]
    const r: Geste[] = [{ icone: m.favorite ? 'coeurplein' : 'coeur', nom: 'Favori', run: () => void favori(m) }]
    if (retouchable) r.push({ icone: 'pinceau', nom: 'Retoucher', run: () => (retouche = true) })
    r.push({ icone: 'plus', nom: 'Album', run: (el) => onalbum(m, el) }, { icone: 'corbeille', nom: 'Corbeille', run: () => ondelete(m) })
    return r
  })

  function plus(m: Media) {
    const r: MenuItem[] = []
    if (aMoi && !m.deleted_at) r.push(
      { label: 'Faire pivoter', run: () => void tourner(m) },
      { label: m.archived ? 'Désarchiver' : 'Archiver', run: () => void archiver(m) },
      { label: 'Télécharger l’original', run: () => void telecharger(m) },
    )
    r.push({ label: 'Informations', run: () => (infos = !infos) })
    menuFrom(boutonPlus!, r)
  }

  const touche = (e: KeyboardEvent) => {
    const cible = e.target as HTMLElement
    if (retouche) return
    if ((cible !== document.body && !cible.closest('.pel-vis')) || cible.closest('input, textarea, video')) return
    if (e.key === 'Escape' && !e.defaultPrevented) onclose()
    else if (e.key === 'ArrowLeft') aller(-1)
    else if (e.key === 'ArrowRight') aller(1)
    else if (e.key === 'i') infos = !infos
  }
</script>

<svelte:window onkeydown={touche} />

{#if media}
  <div class="pel-vis" role="dialog" aria-modal="true" aria-label={media.name} use:pieger data-infos={infos ? '' : undefined}>
    <header class="pel-vis-barre">
      <BoutonIcone icone="gauche" label="Retour" raccourci="Échap" onclick={onclose} />
      <span class="grow pel-vis-titre">{aMoi ? '' : 'Partagée avec toi · '}{quand(media.taken_at)}</span>
      {#if telephone.current}
        <BoutonIcone icone="more" label="Autres actions" bind:element={boutonPlus} onclick={() => plus(media)} />
      {:else}
        {#if media.deleted_at}
          <Bouton compact variante="rose" icone="retablis" onclick={() => onrestore(media)}>Restaurer</Bouton>
        {:else if aMoi}
          <BoutonIcone icone={media.favorite ? 'coeurplein' : 'coeur'} label={media.favorite ? 'Retirer des favoris' : 'Ajouter aux favoris'} actif={media.favorite} onclick={() => favori(media)} />
          <BoutonIcone icone="actualise" label="Faire pivoter" onclick={() => tourner(media)} />
          {#if retouchable}<BoutonIcone icone="pinceau" label="Retoucher" actif={!!media.edits || !!media.rendered} onclick={() => (retouche = true)} />{/if}
          <BoutonIcone icone="plus" label="Ajouter à un album" bind:element={albumBouton} onclick={() => onalbum(media, albumBouton!)} />
          <BoutonIcone icone="boite" label={media.archived ? 'Désarchiver' : 'Archiver'} actif={media.archived} onclick={() => archiver(media)} />
        {/if}
        {#if !media.deleted_at}<BoutonIcone icone="telecharge" label="Télécharger l’original" disabled={telechargement} onclick={() => telecharger(media)} />{/if}
        {#if aMoi && !media.deleted_at}<BoutonIcone icone="corbeille" label="Mettre à la corbeille" onclick={() => ondelete(media)} />{/if}
        <BoutonIcone icone="info" label="Informations" raccourci="I" actif={infos} onclick={() => (infos = !infos)} />
      {/if}
    </header>
    <div class="pel-vis-scene" role="presentation" class:pel-vis-glisse={glisse !== 0} style:--glisse="{glisse}px" onpointerdown={appuyer} onpointermove={glisser} onpointerup={lacher} onpointercancel={lacher}>
      {#if media.kind === 'video'}
        {#if !media.playable}<p class="pel-vis-note">Vidéo en cours de préparation.</p>
        {:else if video}
          <!-- svelte-ignore a11y_media_has_caption -->
          {#key video}<video class="pel-vis-media" src={video} controls autoplay playsinline style:--rotation="{media.rotation}deg" data-rotation={media.rotation || undefined}></video>{/key}
        {:else}<div class="pel-vis-attente"><Attente texte="Ouverture de la vidéo…" erreur={erreurVideo} reessayer={lireVideo} /></div>{/if}
      {:else}
        {#key media.id}<PelliculeImage {media} variante={media.preview ? 'preview' : 'thumbnail'} alt={media.name} class="pel-vis-photo" />{/key}
      {/if}
      {#if i > 0}<button type="button" class="pel-vis-nav pel-vis-prec" aria-label="Précédente" onclick={() => aller(-1)}><Icon name="gauche" size={22} /></button>{/if}
      {#if i >= 0 && i < medias.length - 1}<button type="button" class="pel-vis-nav pel-vis-suiv" aria-label="Suivante" onclick={() => aller(1)}><Icon name="droite" size={22} /></button>{/if}
    </div>
    {#if infos}
      <aside class="pel-vis-infos" aria-label="Informations">
        <div class="pel-vis-infos-tete">
          <h2>Informations</h2>
          {#if telephone.current}<BoutonIcone icone="x" label="Fermer les informations" onclick={() => (infos = false)} />{/if}
        </div>
        <dl>
          <dt>Date</dt><dd>{quand(media.taken_at)}</dd>
          <dt>Fichier</dt><dd class="v-ell" title={media.name}>{media.name}</dd>
          <dt>Taille</dt><dd>{octets(media.size)}{media.width && media.height ? ` · ${media.width} × ${media.height}` : ''}</dd>
          {#if media.camera}<dt>Appareil</dt><dd>{media.camera}</dd>{/if}
          {#if media.place}<dt>Lieu</dt><dd>{media.place}</dd>{/if}
          <dt>Source</dt><dd>{media.device ? 'Sauvegarde du téléphone' : 'Import'}</dd>
          {#if analyse?.labels.length}<dt>Contenu</dt><dd class="pel-vis-etiquettes">{#each analyse.labels as l (l)}<a href={hrefs.pellicule('recherche', l)} onclick={onclose}>{l}</a>{/each}</dd>{/if}
          {#if analyse?.faces.some((f) => f.person_id)}<dt>Personnes</dt><dd class="pel-vis-gens">{#each analyse.faces.filter((f) => f.person_id) as f, k (k)}<a href={hrefs.pellicule('personnes', f.person_id!)} onclick={onclose}>{f.name ?? 'Sans nom'}</a>{/each}</dd>{/if}
        </dl>
      </aside>
    {/if}
    {#if telephone.current}<PelliculeGestes {gestes} label="Actions sur cette photo" />{/if}
  </div>
  {#if retouche}<Editeur {media} onclose={() => (retouche = false)} />{/if}
{/if}
