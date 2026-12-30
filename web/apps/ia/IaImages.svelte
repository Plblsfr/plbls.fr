<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { Alerte, Bouton, EtatVide, Progression, ctx } from '@plbls/ui-svelte'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { hrefs, router } from '../../socle/lib/route.svelte'
  import { ECHANTILLONNEURS, ESPACE_IA, FORMATS, LIBELLES_ACTION, PLANIFICATEURS, familleImage, taille, type ImageGeneree } from './ia'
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
  import IaReglagesAction from './IaReglagesAction.svelte'
  import Lightbox from '../estompe/components/Lightbox.svelte'

  let { nom }: { nom?: string } = $props()
  const CLE = 'images'

  const r = ia.reglages
  const saisie = $derived(ia.saisie(CLE))
  let champ = $state<ReturnType<typeof IaChamp>>()
  let urls = $state<Record<string, string>>({})
  let ouverte = $state<ImageGeneree | null>(null)
  let enGrand = $state(false)

  const pret = $derived(ia.pret('images'))
  const geste = $derived(saisie.pieces.length ? 'retouche' : 'creation')
  const manquants = $derived(ia.composants(ia.modeleActif(geste)).filter((c) => !c.fichier))
  const generation = $derived(ia.generation)
  const element = (i: ImageGeneree): Element => ({ genre: 'image', id: i.nom, titre: i.invite })

  $effect(() => {
    for (const i of ia.index.images) if (!(i.nom in urls)) {
      urls[i.nom] = ''
      void ia.urlImage(i.nom).then((u) => (urls[i.nom] = u)).catch(() => {})
    }
  })

  onDestroy(() => {
    colonne.replier()
    Object.values(urls).forEach((u) => u && URL.revokeObjectURL(u))
  })

  $effect(() => {
    if (!nom) return
    untrack(() => {
      ouverte = ia.index.images.find((i) => i.nom === nom) ?? null
      router.remplacer(hrefs.space(ESPACE_IA, 'images'))
    })
  })

  $effect(() => {
    if (!saisie.partir || !pret) return
    untrack(() => {
      ia.ecrire(CLE, { partir: false })
      void generer()
    })
  })

  async function generer() {
    const invite = saisie.texte.trim()
    if (!invite || generation || ia.video || manquants.length) return
    ia.pannes.images = ''
    try {
      await ia.creerImage(invite, saisie.pieces.map((p) => p.contenu))
    } catch (err) {
      const t = texteErreur(err)
      if (t !== 'annulé') ia.pannes.images = t
    }
  }

  async function completer() {
    for (const c of manquants) if (!(await ia.telecharger('images', c.telechargement.depot, c.telechargement.fichier, false))) return
  }

  function fermer() {
    ouverte = null
    enGrand = false
    champ?.placer()
  }

  async function modifier(i: ImageGeneree) {
    ia.pannes.images = ''
    try {
      ia.ecrire(CLE, { texte: '', pieces: [...saisie.pieces, { nom: i.invite, genre: 'image' as const, contenu: await ia.dataUrlImage(i.nom) }].slice(-4) })
    } catch (e) {
      ia.pannes.images = texteErreur(e)
    }
    fermer()
  }

  completerEntete(() => ({ detail: colonne.large ? 'Sur cet appareil : rien n’en sort' : undefined }))
</script>

{#if !pret}
  <IaPremier genre="images" question={saisie.partir ? saisie.texte : ''} pieces={saisie.partir ? saisie.pieces : []} />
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
              <button class="ia-vignette" aria-label="Ouvrir : {i.invite}" onclick={() => { ouverte = i; enGrand = false }} use:ctx={() => menu(element(i))}>{#if urls[i.nom]}<img src={urls[i.nom]} alt="" />{/if}</button>
            {/each}
          </div>
        {:else}
          <EtatVide icone="image" titre="Décris une image" texte="Elle est créée sur cet appareil et reste chiffrée ici. La première peut prendre une minute de plus, le temps que l’IA se charge." />
        {/if}
      </div>

      <IaChamp bind:this={champ} cle={CLE} mode="image" placeholder={saisie.pieces.length ? 'Ce qu’il faut changer, par exemple : en hiver, sous la neige' : 'Un phare sous l’orage, peinture à l’huile'} label="Description de l’image" occupe={!!generation} desactive={!!manquants.length || !!ia.video} onenvoyer={generer} onarreter={() => generation && ia.annuler(generation.id)}>
        {#snippet avant()}
          {#if ia.pannes.images}<IaErreur brut={ia.pannes.images} reessayer={generer} />{/if}
          <IaTravaux prefixe="hf-" genre="images" />
          {#if manquants.length && !manquants.some((c) => ia.enRoute(c.telechargement))}
            <Alerte ton="info">Il manque {manquants.length > 1 ? `${manquants.length} fichiers` : 'un fichier'} à cette IA pour {geste === 'creation' ? 'créer' : 'modifier'} une image.
              {#snippet action()}<Bouton compact onclick={() => void completer()}>Télécharger ({taille(manquants.reduce((n, c) => n + (c.telechargement.fichier.taille ?? 0), 0))})</Bouton>{/snippet}
            </Alerte>
          {/if}
        {/snippet}
        {#snippet outils()}
          <IaChoixModele options={ia.options(ia.modelesPour(geste))} actif={ia.modeleActif(geste)} genre="images" desactive={!!(ia.generation || ia.video)} onchoisir={(f) => { ia.choisirModeleImage(geste, f); champ?.placer() }} />
          <Bouton variante="contour" compact icone="reglages" class="ia-regler" aria-label="Modèle et réglages" aria-expanded={colonne.ouverte} onclick={() => colonne.regler(!colonne.ouverte)}>Réglages</Bouton>
        {/snippet}
      </IaChamp>
    </section>

    {#if colonne.ouverte}
      <IaPanneau titre="Modèle et réglages" onfermer={() => colonne.regler(false)}>
        <section>
          <div class="plbls-field">
            <label class="plbls-field__label" for="ia-format">Format</label>
            <select id="ia-format" class="plbls-input plbls-select" bind:value={r.format}>{#each FORMATS as f, i (f.label)}<option value={i}>{f.label}</option>{/each}</select>
            <span class="v-note">Quand tu modifies une image, le format suit celui de la première.</span>
          </div>
          <div class="plbls-field">
            <label class="plbls-field__label" for="ia-negatif">À éviter</label>
            <textarea id="ia-negatif" class="plbls-input plbls-textarea" rows="2" bind:value={r.negatif} placeholder="flou, texte, filigrane"></textarea>
          </div>
        </section>
        <details class="ia-technique">
          <summary>Détails techniques</summary>
          <IaReglagesAction action="creation" onerreur={(m) => (ia.pannes.images = m)} />
          <IaReglagesAction action="retouche" onerreur={(m) => (ia.pannes.images = m)} />
          <section>
            <h3>Commun</h3>
            <div class="plbls-field">
              <label class="plbls-field__label" for="ia-echantillonneur">Échantillonneur</label>
              <select id="ia-echantillonneur" class="plbls-input plbls-select" bind:value={r.echantillonneur}>{#each ECHANTILLONNEURS as e (e.valeur)}<option value={e.valeur}>{e.label}</option>{/each}</select>
            </div>
            <div class="plbls-field">
              <label class="plbls-field__label" for="ia-planificateur">Planificateur</label>
              <select id="ia-planificateur" class="plbls-input plbls-select" bind:value={r.planificateur}>{#each PLANIFICATEURS as p (p.valeur)}<option value={p.valeur}>{p.label}</option>{/each}</select>
            </div>
            <div class="plbls-field">
              <label class="plbls-field__label" for="ia-graine">Graine (−1 : aléatoire)</label>
              <input id="ia-graine" class="plbls-input" type="number" bind:value={r.graine} />
            </div>
          </section>
        </details>
      </IaPanneau>
    {/if}
  </div>
{/if}

{#if ouverte}
  {@const i = ouverte}
  <IaFenetre titre="Image" p={element(i)} detail="{ia.nom(i.modele)} · {i.largeur} × {i.hauteur} · {new Date(i.date).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })}" onreprendre={() => { ia.ecrire(CLE, { texte: i.invite }); fermer() }} onclose={fermer}>
    {#if urls[i.nom]}<button class="ia-agrandir" title="Afficher en grand" onclick={() => (enGrand = true)}><img src={urls[i.nom]} alt={i.invite} /></button>{/if}
    {#snippet liens()}<Bouton variante="lien" compact onclick={() => (enGrand = true)}>Afficher en grand</Bouton>{/snippet}
    {#snippet boutons()}<Bouton variante="contour" icone="crayon" onclick={() => modifier(i)}>Modifier cette image</Bouton>{/snippet}
  </IaFenetre>
  {#if enGrand && urls[i.nom]}<Lightbox src={urls[i.nom]} name="{i.nom}.png" onclose={() => (enGrand = false)} />{/if}
{/if}

<style>
  .ia-galerie-zone { flex: 1; min-height: 0; overflow-y: auto; padding: var(--espace-4); }
  .ia-galerie { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 8px; }
  .ia-vignette { aspect-ratio: 1; padding: 0; border: 0; border-radius: var(--r-s); overflow: hidden; background: var(--papier-2); cursor: pointer; }
  .ia-vignette img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ia-attente { cursor: default; display: flex; flex-direction: column; justify-content: center; gap: 8px; padding: var(--espace-3); box-sizing: border-box; }
  .ia-attente p { margin: 0; font-size: 14px; color: var(--gris); }
  .ia-agrandir { align-self: center; padding: 0; border: 0; background: none; cursor: zoom-in; display: flex; }
</style>
