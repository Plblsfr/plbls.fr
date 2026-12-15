<script lang="ts">
  import { onDestroy } from 'svelte'
  import { Alerte, Bouton, BoutonIcone, EtatVide, Modal, Progression, confirmer } from '@plbls/ui-svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { ESPACE_IA, FORMATS, nomLisible, nouvelId, type ImageGeneree } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import IaMoteur from './IaMoteur.svelte'

  let { onmenu }: { onmenu: () => void } = $props()

  const modeles = $derived(ia.modeles.filter((m) => m.genre === 'images'))
  let modele = $state(ia.index.modeleImages)
  let invite = $state('')
  let negatif = $state('')
  let format = $state(0)
  let etapes = $state(20)
  let guidage = $state(7)
  let graine = $state(-1)
  let requete = $state<string | null>(null)
  let part = $state(0)
  let erreur = $state('')
  let urls = $state<Record<string, string>>({})
  let ouverte = $state<ImageGeneree | null>(null)

  $effect(() => {
    if (!modeles.some((m) => m.fichier === modele) && modeles.length) modele = modeles[0].fichier
  })

  $effect(() => {
    for (const i of ia.index.images) if (!(i.nom in urls)) {
      urls[i.nom] = ''
      void ia.urlImage(i.nom).then((u) => (urls[i.nom] = u)).catch(() => {})
    }
  })

  onDestroy(() => Object.values(urls).forEach((u) => u && URL.revokeObjectURL(u)))

  async function generer(e: SubmitEvent) {
    e.preventDefault()
    if (!invite.trim() || requete) return
    erreur = ''
    part = 0
    requete = nouvelId()
    ia.activite()
    const { largeur, hauteur } = FORMATS[format]
    try {
      await ia.generer({ modele, invite: invite.trim(), negatif: negatif.trim(), largeur, hauteur, etapes, guidage, graine }, (p) => { part = p; ia.activite() }, requete)
    } catch (err) {
      const t = texteErreur(err)
      if (t !== 'annulé') erreur = t
    } finally {
      requete = null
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
  <div class="main-head-t"><h1 class="v-ell">Images</h1></div>
</header>

{#if !ia.etat?.images.installe}
  <IaMoteur genre="images" />
{:else if !modeles.length}
  <EtatVide icone="image" titre="Aucun modèle d’images">
    Télécharge un modèle (SD 1.5, SDXL) depuis Hugging Face ou importe un fichier présent sur cet appareil.
    {#snippet action()}<Bouton onclick={() => router.go(hrefs.space(ESPACE_IA, 'modeles'))}>Ajouter un modèle</Bouton>{/snippet}
  </EtatVide>
{:else}
  <div class="ia-images">
    <form class="ia-form" onsubmit={generer}>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-img-modele">Modèle</label>
        <select id="ia-img-modele" class="plbls-input plbls-select" bind:value={modele} disabled={!!requete}>
          {#each modeles as m (m.fichier)}<option value={m.fichier}>{nomLisible(m.fichier)}</option>{/each}
        </select>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-invite">Description de l’image</label>
        <textarea id="ia-invite" class="plbls-input plbls-textarea" rows="3" bind:value={invite} placeholder="Un phare sous l’orage, peinture à l’huile"></textarea>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-negatif">À éviter</label>
        <input id="ia-negatif" class="plbls-input" bind:value={negatif} placeholder="flou, texte, filigrane" />
      </div>
      <div class="ia-grille">
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-format">Format</label>
          <select id="ia-format" class="plbls-input plbls-select" bind:value={format}>{#each FORMATS as f, i (f.label)}<option value={i}>{f.label}</option>{/each}</select>
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-etapes">Étapes</label>
          <input id="ia-etapes" class="plbls-input" type="number" min="1" max="150" bind:value={etapes} />
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-guidage">Guidage</label>
          <input id="ia-guidage" class="plbls-input" type="number" min="0" max="30" step="0.5" bind:value={guidage} />
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-graine">Graine (−1 : aléatoire)</label>
          <input id="ia-graine" class="plbls-input" type="number" bind:value={graine} />
        </div>
      </div>
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      {#if requete}
        <Progression label="Génération de l’image" valeur={part} max={1} indetermine={part === 0} />
        <Bouton variante="contour" onclick={() => requete && ia.annuler(requete)}>Arrêter</Bouton>
      {:else}
        <Bouton type="submit" disabled={!invite.trim()}>Générer</Bouton>
      {/if}
      <p class="v-note">Le premier lancement charge le modèle en mémoire : il peut prendre une minute.</p>
    </form>

    <section class="ia-galerie" aria-label="Images générées">
      {#each ia.index.images as i (i.nom)}
        <button class="ia-vignette" onclick={() => (ouverte = i)} title={i.invite}>{#if urls[i.nom]}<img src={urls[i.nom]} alt={i.invite} />{/if}</button>
      {:else}
        <EtatVide discret>Les images générées s’affichent ici. Elles restent chiffrées sur cet appareil.</EtatVide>
      {/each}
    </section>
  </div>
{/if}

{#if ouverte}
  <Modal title="Image" wide onclose={() => (ouverte = null)}>
    <figure class="ia-grande">
      {#if urls[ouverte.nom]}<img src={urls[ouverte.nom]} alt={ouverte.invite} />{/if}
      <figcaption><p>{ouverte.invite}</p><span class="v-note">{nomLisible(ouverte.modele)} · {ouverte.largeur} × {ouverte.hauteur} · {new Date(ouverte.date).toLocaleString('fr-FR')}</span></figcaption>
    </figure>
    {#snippet pied()}
      <Bouton variante="contour" danger icone="corbeille" onclick={() => ouverte && supprimer(ouverte)}>Supprimer</Bouton>
      <Bouton variante="contour" onclick={() => { invite = ouverte?.invite ?? invite; ouverte = null }}>Réutiliser la description</Bouton>
    {/snippet}
  </Modal>
{/if}

<style>
  .ia-images { flex: 1; min-height: 0; overflow-y: auto; display: grid; grid-template-columns: minmax(260px, 360px) 1fr; gap: var(--espace-4); padding: var(--espace-4); align-items: start; }
  .ia-form { display: flex; flex-direction: column; gap: var(--espace-3); position: sticky; top: 0; }
  .ia-grille { display: grid; grid-template-columns: 1fr 1fr; gap: var(--espace-2); }
  .ia-galerie { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 8px; }
  .ia-vignette { aspect-ratio: 1; padding: 0; border: 0; border-radius: var(--r-s); overflow: hidden; background: var(--papier-2); cursor: pointer; }
  .ia-vignette img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ia-grande { margin: 0; display: flex; flex-direction: column; gap: 8px; }
  .ia-grande img { max-width: 100%; max-height: 70vh; object-fit: contain; align-self: center; border-radius: var(--r-s); }
  .ia-grande p { margin: 0; }
  @media (max-width: 760px) { .ia-images { grid-template-columns: 1fr; } .ia-form { position: static; } }
</style>
