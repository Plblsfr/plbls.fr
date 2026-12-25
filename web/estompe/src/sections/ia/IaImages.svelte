<script lang="ts">
  import { onDestroy } from 'svelte'
  import { Alerte, Bouton, BoutonIcone, Etiquette, EtatVide, Icon, Modal, Progression, confirmer, ctx } from '@plbls/ui-svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { hrefs, router } from '../../lib/route.svelte'
  import { ECHANTILLONNEURS, ESPACE_IA, FORMATS, LIBELLES_ACTION, PLANIFICATEURS, nomLisible, type ImageGeneree, type Piece } from './ia'
  import { lirePiece } from './fichiers'
  import { ia, texteErreur } from './ia.svelte'
  import IaMoteur from './IaMoteur.svelte'
  import IaTravaux from './IaTravaux.svelte'
  import IaReglagesAction from './IaReglagesAction.svelte'
  import Lightbox from '../../components/Lightbox.svelte'

  let { onmenu }: { onmenu: () => void } = $props()

  const r = ia.reglages
  const modeles = $derived(ia.modelesImages('modele'))
  let invite = $state('')
  let sources = $state<Piece[]>([])
  let panneau = $state(false)
  $effect(() => { if (panneau && matchMedia('(max-width: 1180px)').matches) return fermableParRetour(() => (panneau = false)) })
  let erreur = $state('')
  let urls = $state<Record<string, string>>({})
  let ouverte = $state<ImageGeneree | null>(null)
  let enGrand = $state(false)

  const action = $derived(sources.length ? 'retouche' : 'creation')
  const manquants = $derived(ia.composants(ia.modeleActif(action)).filter((c) => !c.fichier))
  const generation = $derived(ia.generation)

  $effect(() => {
    for (const i of ia.index.images) if (!(i.nom in urls)) {
      urls[i.nom] = ''
      void ia.urlImage(i.nom).then((u) => (urls[i.nom] = u)).catch(() => {})
    }
  })

  onDestroy(() => Object.values(urls).forEach((u) => u && URL.revokeObjectURL(u)))

  async function generer() {
    if (!invite.trim() || generation || manquants.length) return
    erreur = ''
    try {
      await ia.creerImage(invite.trim(), sources.map((p) => p.contenu))
    } catch (err) {
      const t = texteErreur(err)
      if (t !== 'annulé') erreur = t
    }
  }

  const brouillon = ia.prendreBrouillon('image')
  if (brouillon) {
    invite = brouillon.texte
    sources = brouillon.pieces
    void generer()
  }

  async function ajouter(fichiers: FileList | File[] | null | undefined) {
    erreur = ''
    try {
      for (const f of fichiers ?? []) {
        const p = await lirePiece(f)
        if (p.genre !== 'image') throw new Error(`« ${f.name} » n’est pas une image`)
        sources = [...sources, p].slice(-4)
      }
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  async function modifier(i: ImageGeneree) {
    erreur = ''
    try {
      sources = [...sources, { nom: `${i.nom}.png`, genre: 'image' as const, contenu: await ia.dataUrlImage(i.nom) }].slice(-4)
      invite = ''
      ouverte = null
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

  async function supprimer(i: ImageGeneree) {
    if (!(await confirmer({ titre: 'Supprimer l’image', message: 'Supprimer définitivement cette image ?', action: 'Supprimer', destructif: true }))) return
    ouverte = null
    await ia.supprimerImage(i.nom).catch((e) => (erreur = texteErreur(e)))
  }

</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t ia-titre"><h1 class="v-ell">Images</h1><Etiquette icone="cadenas" titre="Rien ne quitte cet appareil">sur cet appareil</Etiquette></div>
  <div class="main-head-actions">
    <BoutonIcone icone="panneau" label="Modèle et réglages" class="ia-bascule" actif={panneau} onclick={() => (panneau = !panneau)} disabled={!modeles.length} />
  </div>
</header>

{#if !ia.etat?.images.installe}
  <IaMoteur genre="images" />
{:else if !modeles.length}
  <EtatVide icone="image" titre="Aucun modèle d’images">
    Télécharge un modèle (SD 1.5, SDXL, Z-Image) depuis Hugging Face ou importe un fichier présent sur cet appareil.
    {#snippet action()}<Bouton onclick={() => router.go(hrefs.space(ESPACE_IA, 'modeles'))}>Ajouter un modèle</Bouton>{/snippet}
  </EtatVide>
{:else}
  <div class="ia-atelier">
    <section class="ia-centre">
      <div class="ia-galerie-zone" use:garderPlace={ia.places}>
        {#if generation || ia.index.images.length}
          <div class="ia-galerie" aria-label="Images générées">
            {#if generation}
              <div class="ia-vignette ia-attente" role="status">
                <Progression label={LIBELLES_ACTION[generation.action]} valeur={generation.part} max={1} indetermine={generation.part === 0} />
                <span class="v-note">{LIBELLES_ACTION[generation.action]}{generation.part ? ` : ${Math.round(generation.part * 100)} %` : '…'}</span>
                <p class="v-ell">{generation.invite}</p>
              </div>
            {/if}
            {#each ia.index.images as i (i.nom)}
              <button class="ia-vignette" onclick={() => { ouverte = i; enGrand = false }} title={i.invite} use:ctx={() => [{ label: 'Supprimer l’image', danger: true, run: () => void supprimer(i) }]}>{#if urls[i.nom]}<img src={urls[i.nom]} alt={i.invite} />{/if}</button>
            {/each}
          </div>
        {:else}
          <EtatVide icone="image" titre="Décris une image" texte="Elle est générée sur cet appareil et reste chiffrée ici. Le premier lancement charge le modèle en mémoire : il peut prendre une minute." />
        {/if}
      </div>

      <form class="ia-saisie" onsubmit={(e) => { e.preventDefault(); void generer() }} ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); void ajouter(e.dataTransfer?.files) }}>
        {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
        {#if manquants.length}<Alerte ton="info">Le modèle de {action === 'creation' ? 'création' : 'retouche'} a besoin de : {manquants.map((c) => c.telechargement.libelle).join(', ')}. Télécharge-les dans le panneau des réglages.</Alerte>{/if}
        <div class="ia-boite">
          {#if sources.length}
            <ul class="ia-pieces">
              {#each sources as p, i (i)}
                <li class="v-chip"><img src={p.contenu} alt="" /><span class="v-ell">{p.nom}</span><BoutonIcone icone="x" taille="sm" label="Retirer {p.nom}" onclick={() => (sources = sources.filter((_, j) => j !== i))} /></li>
              {/each}
            </ul>
          {/if}
          <div class="ia-saisie-ligne">
            <label class="v-ib ia-joindre" title="Joindre des images à modifier">
              <Icon name="trombone" size={18} /><span class="plbls-sr-only">Joindre des images à modifier</span>
              <input type="file" accept="image/*" multiple hidden onchange={(e) => { void ajouter(e.currentTarget.files); e.currentTarget.value = '' }} />
            </label>
            <textarea class="grow" rows="1" placeholder={sources.length ? 'Ce qu’il faut changer, par exemple : en hiver, sous la neige' : 'Un phare sous l’orage, peinture à l’huile (Maj+Entrée : nouvelle ligne)'} aria-label="Description de l’image" bind:value={invite} onkeydown={clavier} onpaste={(e) => { const f = [...(e.clipboardData?.files ?? [])]; if (f.length) { e.preventDefault(); void ajouter(f) } }}></textarea>
            {#if generation}
              <BoutonIcone icone="pause" label="Arrêter" class="ia-envoi" onclick={() => generation && ia.annuler(generation.id)} />
            {:else}
              <BoutonIcone type="submit" icone="envoi" label="Générer" class="ia-envoi" disabled={!invite.trim() || !!manquants.length} />
            {/if}
          </div>
        </div>
      </form>
    </section>

    <aside class="ia-panneau" class:ouvert={panneau} aria-label="Modèle et réglages">
      <div class="ia-ligne"><h2 class="ia-sous-titre">Réglages</h2><BoutonIcone icone="x" taille="sm" label="Fermer le panneau" class="ia-fermer" onclick={() => (panneau = false)} /></div>
      <IaReglagesAction action="creation" onerreur={(m) => (erreur = m)} />
      <IaReglagesAction action="retouche" onerreur={(m) => (erreur = m)} />
      <IaTravaux prefixe="hf-" />

      <section>
        <h2>Commun</h2>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-format">Format (création)</label>
          <select id="ia-format" class="plbls-input plbls-select" bind:value={r.format}>{#each FORMATS as f, i (f.label)}<option value={i}>{f.label}</option>{/each}</select>
          <span class="v-note">En retouche, le format suit celui de la première image.</span>
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-echantillonneur">Échantillonneur</label>
          <select id="ia-echantillonneur" class="plbls-input plbls-select" bind:value={r.echantillonneur}>{#each ECHANTILLONNEURS as e (e.valeur)}<option value={e.valeur}>{e.label}</option>{/each}</select>
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-planificateur">Planificateur</label>
          <select id="ia-planificateur" class="plbls-input plbls-select" bind:value={r.planificateur}>{#each PLANIFICATEURS as p (p.valeur)}<option value={p.valeur}>{p.label}</option>{/each}</select>
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-negatif">À éviter</label>
          <textarea id="ia-negatif" class="plbls-input plbls-textarea" rows="2" bind:value={r.negatif} placeholder="flou, texte, filigrane"></textarea>
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-graine">Graine (−1 : aléatoire)</label>
          <input id="ia-graine" class="plbls-input" type="number" bind:value={r.graine} />
        </div>
      </section>
    </aside>
  </div>
{/if}

{#if ouverte}
  <Modal title="Image" onclose={() => (ouverte = null)}>
    <figure class="ia-grande">
      {#if urls[ouverte.nom]}<button class="ia-agrandir" title="Afficher en grand" onclick={() => (enGrand = true)}><img src={urls[ouverte.nom]} alt={ouverte.invite} /></button>{/if}
      <figcaption><p>{ouverte.invite}</p><span class="v-note">{nomLisible(ouverte.modele)} · {ouverte.largeur} × {ouverte.hauteur} · {new Date(ouverte.date).toLocaleString('fr-FR')}</span></figcaption>
    </figure>
    {#snippet pied()}
      <Bouton variante="contour" danger icone="corbeille" onclick={() => ouverte && supprimer(ouverte)}>Supprimer</Bouton>
      <Bouton variante="contour" icone="agrandir" onclick={() => (enGrand = true)}>Afficher en grand</Bouton>
      <Bouton variante="contour" icone="crayon" onclick={() => ouverte && modifier(ouverte)}>Modifier cette image</Bouton>
      <Bouton variante="contour" onclick={() => { invite = ouverte?.invite ?? invite; ouverte = null }}>Réutiliser la description</Bouton>
    {/snippet}
  </Modal>
  {#if enGrand && urls[ouverte.nom]}<Lightbox src={urls[ouverte.nom]} name="{ouverte.nom}.png" onclose={() => (enGrand = false)} />{/if}
{/if}

<style>
  .ia-sous-titre { margin: 0; font-size: 12px; font-weight: 600; color: var(--gris); }
  .ia-titre { display: flex; align-items: center; gap: var(--espace-3); min-width: 0; }
  .ia-galerie-zone { flex: 1; min-height: 0; overflow-y: auto; padding: var(--espace-4); }
  .ia-galerie { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 8px; }
  .ia-vignette { aspect-ratio: 1; padding: 0; border: 0; border-radius: var(--r-s); overflow: hidden; background: var(--papier-2); cursor: pointer; }
  .ia-vignette img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ia-attente { cursor: default; display: flex; flex-direction: column; justify-content: center; gap: 8px; padding: var(--espace-3); box-sizing: border-box; }
  .ia-attente p { margin: 0; font-size: 13px; color: var(--gris); }
  .ia-grande { margin: 0; display: flex; flex-direction: column; gap: 8px; }
  :global(plbls-modal:has(.ia-grande) .plbls-modal) { max-width: 760px; }
  .ia-agrandir { align-self: center; padding: 0; border: 0; background: none; cursor: zoom-in; display: flex; }
  .ia-grande img { max-width: 100%; max-height: 54dvh; object-fit: contain; align-self: center; border-radius: var(--r-s); }
  .ia-grande p { margin: 0; }
</style>
