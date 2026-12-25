<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, EtatVide, Etiquette, Icon, Segments, confirmer, Attente } from '@plbls/ui-svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { onMount } from 'svelte'
  import { ARCHITECTURES_STRATA, AVIS, CONTEXTES, estimerModele, etalonnage, kilo, memoireContexte, nomLisible, taille, usageModele, type Depot, type FichierHf, type Genre, type Memoire, type Modele } from './ia'
  import { garderPlace } from '../../lib/place.svelte'
  import { appeler, ia, texteErreur } from './ia.svelte'
  import IaTravaux from './IaTravaux.svelte'
  import IaStrata from './IaStrata.svelte'

  let { importable }: { importable: boolean } = $props()

  const vues = $derived(ia.vues)
  const genre = $derived(vues.genre)
  let depots = $state<Depot[] | null>(null)
  let depot = $state<string | null>(null)
  let fichiers = $state<FichierHf[] | null>(null)
  let erreur = $state('')
  let cherche = $state(false)
  let panne = $state('')

  const strata = $derived(genre === 'texte' && !!ia.etat?.strata?.installe)
  const locaux = $derived(ia.modeles.filter((m) => m.genre === genre))
  const options = $derived([{ valeur: 'texte' as Genre, label: 'Texte et fichiers' }, ...(ia.etat?.images.disponible ? [{ valeur: 'images' as Genre, label: 'Images' }, { valeur: 'loras' as Genre, label: 'LoRAs' }, { valeur: 'videos' as Genre, label: 'Vidéos' }] : [])])

  const exemple = $derived(genre === 'texte' ? 'Par exemple : gemma 3, qwen3, mistral' : genre === 'loras' ? 'Par exemple : z-image lora, sdxl style' : genre === 'videos' ? 'Par exemple : wan2.2 gguf' : 'Par exemple : z-image, qwen image edit, sdxl')

  async function tenter(f: () => Promise<unknown>) {
    erreur = ''
    try {
      await f()
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  function changerGenre() {
    panne = ''
    depots = null
    depot = null
    fichiers = null
    if (vues.modele.trim()) void chercher(vues.modele)
  }

  async function chercher(texte: string) {
    depot = null
    fichiers = null
    if (!texte.trim()) return void (depots = null)
    cherche = true
    try {
      depots = await appeler<Depot[]>('ia_hf_chercher', { genre, texte })
      panne = ''
    } catch (e) {
      panne = texteErreur(e)
    } finally {
      cherche = false
    }
  }

  onMount(() => { if (vues.modele.trim()) void chercher(vues.modele) })

  async function ouvrir(id: string) {
    depot = id
    fichiers = null
    try {
      fichiers = await appeler<FichierHf[]>('ia_hf_fichiers', { genre, depot: id })
      panne = ''
    } catch (e) {
      panne = texteErreur(e)
    }
  }

  async function supprimer(m: Modele) {
    if (await confirmer({ titre: 'Supprimer le modèle', message: `Supprimer « ${nomLisible(m.fichier)} » (${taille(m.taille)}) de cet appareil ?`, action: 'Supprimer', destructif: true })) await tenter(() => ia.supprimerModele(m))
  }

  let memoires = $state<Record<string, Memoire | null>>({})
  const textes = $derived(ia.modeles.filter((m) => m.genre === 'texte' && !m.projecteur && !m.manquantes))

  $effect(() => {
    for (const m of textes) {
      if (m.fichier in memoires) continue
      memoires[m.fichier] = null
      void appeler<Memoire>('ia_gabarit', { fichier: m.fichier }).then((r) => (memoires[m.fichier] = r), () => {})
    }
  })

  function estimer(m: Modele, contexte: number | null) {
    const mem = memoires[m.fichier]
    if (!mem) return null
    const moteur = ia.reglagesModele(m.fichier).moteur
    return estimerModele(m.taille, mem.gabarit, mem, contexte ? memoireContexte(mem.gabarit, contexte, moteur.cache_k, moteur.cache_v) : 0)
  }

  const facteur = $derived(etalonnage(textes.flatMap((m) => {
    const mesure = ia.index.vitesses?.[m.fichier]
    const e = mesure ? estimer(m, ia.reglagesModele(m.fichier).contexte) : null
    return mesure && e?.vitesse ? [{ mesure, estime: e.vitesse }] : []
  })))

  function resume(m: Modele) {
    const contexte = ia.reglagesModele(m.fichier).contexte
    const e = estimer(m, contexte)
    if (!e) return ''
    const mesure = ia.index.vitesses?.[m.fichier]
    const ou = e.place === 'vram' ? 'carte graphique' : e.place === 'mixte' ? 'déborde en mémoire vive' : e.place === 'ram' ? 'mémoire vive' : e.place === 'disque' ? 'trop grand pour cet appareil' : ''
    const vitesse = e.vitesse ? ` · ≈ ${Math.round(e.vitesse * facteur)} tok/s` : ''
    return `≈ ${taille(e.total)}${contexte ? '' : ' sans le contexte'}${ou ? ` · ${ou}` : ''}${vitesse}${mesure ? ` (mesuré : ${Math.round(mesure)})` : ''}`
  }

  function regler(m: Modele, valeur: string) {
    const r = ia.reglagesModele(m.fichier)
    void tenter(() => ia.enregistrerReglagesModele(m.fichier, { ...r, contexte: valeur ? Number(valeur) : null }))
  }

  const present = (f: FichierHf) => !!depot && ia.modeles.some((m) => m.fichier === `${depot?.replace('/', '__')}--${f.chemin.split('/').pop()}` && !m.manquantes)

  completerEntete(() => ({ recherche: { label: 'Rechercher un modèle sur Hugging Face', placeholder: exemple, valeur: vues.modele, delai: 400, oninput: (v) => (vues.modele = v), onrecherche: (v) => void chercher(v) }, action: importable ? action : undefined }))
</script>

{#snippet action()}<Bouton icone="dossier" onclick={() => tenter(() => ia.importer(genre))}>Importer un fichier</Bouton>{/snippet}

<div class="ia-page" use:garderPlace={ia.places}>
  {#if options.length > 1}<Segments {options} bind:valeur={vues.genre} label="Type de modèle" onchange={changerGenre} />{/if}
  {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
  <IaTravaux prefixe="hf-" />

  {#if !vues.modele.trim()}
  <section>
    <h2 class="side-title">Sur cet appareil</h2>
    {#if locaux.length}
      <ul class="ia-liste">
        {#each locaux as m (m.fichier)}
          <li>
            <Icon name={m.projecteur ? 'oeil' : genre === 'texte' ? 'bulle' : genre === 'videos' ? 'film' : 'image'} size={18} />
            <div class="grow ia-infos"><strong class="v-ell" title={m.fichier}>{nomLisible(m.fichier)}</strong><span class="v-note">{taille(m.taille)} · {usageModele(m.genre, m.fichier)}</span>{#if memoires[m.fichier]}{@const mem = memoires[m.fichier]}{@const choisi = ia.reglagesModele(m.fichier).contexte}<div class="ia-estim"><select class="plbls-input plbls-select" aria-label="Contexte de {nomLisible(m.fichier)}" title="Contexte par défaut des discussions avec ce modèle" value={choisi == null ? '' : String(choisi)} onchange={(e) => regler(m, e.currentTarget.value)}>{#each CONTEXTES as c (c)}<option value={c == null ? '' : String(c)} disabled={c != null && !!mem?.gabarit.contexte_max && c > mem.gabarit.contexte_max}>{c == null ? 'Contexte auto' : `Contexte ${kilo(c)}`}</option>{/each}</select><span class="v-note" title="Estimation : poids du modèle et cache du contexte, vitesse d’écriture selon la part des poids lue à chaque jeton et la mémoire où elle se trouve, recalée sur les vitesses mesurées dans tes discussions.">{resume(m)}</span></div>{/if}{#if m.manquantes}<span class="v-note ia-manque">{m.manquantes} partie{m.manquantes > 1 ? 's' : ''} manquante{m.manquantes > 1 ? 's' : ''} : retélécharge ce modèle depuis Hugging Face.</span>{/if}</div>
            {#if strata && !m.projecteur && !m.manquantes && ARCHITECTURES_STRATA.includes(memoires[m.fichier]?.gabarit.architecture ?? '')}<Bouton variante="contour" compact title="Lancer ce fichier avec le moteur Strata" disabled={!!ia.journalStrata?.id} onclick={() => tenter(() => ia.preparerStrata(`strata:fichier/${m.fichier}`))}>Strata</Bouton>{/if}
            <BoutonIcone icone="corbeille" label="Supprimer {nomLisible(m.fichier)}" titre="Supprimer" onclick={() => supprimer(m)} />
          </li>
        {/each}
      </ul>
    {:else}
      <EtatVide discret>{genre === 'videos' ? 'Aucun modèle de vidéos. Le plus simple : les modèles conseillés de la page Vidéos, téléchargés avec leurs composants.' : genre === 'loras' ? 'Aucun LoRA. Un LoRA (safetensors) ajuste un modèle d’images de la même base (SDXL, Z-Image…) : choisis-le ensuite dans la page Images.' : genre === 'texte' ? 'Aucun modèle de texte. Les modèles au format GGUF sont pris en charge.' : 'Aucun modèle d’images. SD 1.5 et SDXL en un fichier (safetensors ou GGUF), Z-Image (création) ou Qwen-Image-Edit (retouche), avec leurs composants téléchargeables depuis la page Images.'}</EtatVide>
    {/if}
  </section>

  {#if strata}<IaStrata {tenter} />{/if}
  {/if}

  <section>
    <h2 class="side-title">Hugging Face</h2>
    {#if !depot && (cherche || panne)}
      <Attente erreur={panne} reessayer={() => chercher(vues.modele)} texte="Recherche…" />
    {:else if depot}
      <div class="ia-titre"><Bouton variante="discret" compact icone="gauche" onclick={() => { depot = null; fichiers = null; panne = '' }}>Résultats</Bouton><strong class="v-ell">{depot}</strong></div>
      {#if !fichiers}
        <Attente erreur={panne} reessayer={() => ouvrir(depot!)} texte="Lecture des fichiers…" />
      {:else if !fichiers.length}
        <EtatVide discret>Aucun fichier compatible dans ce dépôt.</EtatVide>
      {:else}
        <ul class="ia-liste">
          {#each fichiers as f (f.chemin)}
            <li>
              <Icon name={f.projecteur ? 'oeil' : 'file'} size={18} />
              <div class="grow ia-infos"><span class="v-ell" title={f.chemin}>{f.chemin}</span><span class="v-note">{taille(f.taille)}{(f.parties ?? 1) > 1 ? ` · en ${f.parties} parties, toutes téléchargées` : ''} · {usageModele(genre, `${depot}--${f.chemin}`)}</span>{#if f.avis && f.avis !== 'fluide'}<span class="v-note">{AVIS[f.avis].detail}</span>{/if}</div>
              {#if f.avis}<Etiquette ton={AVIS[f.avis].ton} titre={AVIS[f.avis].detail}>{AVIS[f.avis].texte}</Etiquette>{/if}
              {#if present(f)}<span class="v-tag">Téléchargé</span>{:else}<Bouton variante="contour" compact icone="telecharge" disabled={ia.travaux.some((t) => t.libelle.startsWith(f.chemin.split('/').pop() ?? f.chemin))} onclick={() => tenter(() => ia.telecharger(genre, depot ?? '', f))}>Télécharger</Bouton>{/if}
            </li>
          {/each}
        </ul>
        {#if genre === 'texte'}<p class="v-note">Choisis une quantification (Q4_K_M est un bon compromis). L’étiquette compare la taille du fichier à la mémoire de cet appareil et vérifie que le moteur installé connaît le modèle. Pour lire les images, télécharge aussi le fichier mmproj du même dépôt.</p>
        {:else if genre === 'videos'}<p class="v-note">Seuls FastWan 2.2 TI2V 5B et Wan 2.2 TI2V 5B, T2V A14B et I2V A14B sont préréglés : prends le fichier du modèle (pour les A14B, celui « LowNoise »), les autres composants se téléchargent depuis la page Vidéos.</p>
        {:else if genre === 'loras'}<p class="v-note">Le nom du fichier ou du dépôt indique d’habitude le modèle de base. S’il n’est pas reconnu, vérifie-le sur la page du dépôt : un LoRA ne marche qu’avec un modèle de la même base.</p>
        {:else}<p class="v-note">Les modèles de création servent à créer des images ; seuls les modèles de retouche (Qwen-Image-Edit) modifient une image sans la redessiner entièrement. Les composants demandés se téléchargent ensuite depuis la page Images.</p>{/if}
      {/if}
    {:else if depots}
      {#if depots.length}
        <ul class="ia-liste">
          {#each depots as d (d.id)}
            <li>
              <button class="ia-depot grow" onclick={() => ouvrir(d.id)}><strong class="v-ell">{d.id}</strong><span class="v-note">{d.telechargements.toLocaleString('fr-FR')} téléchargements · {d.aimes.toLocaleString('fr-FR')} j’aime</span></button>
              <Icon name="droite" size={16} />
            </li>
          {/each}
        </ul>
      {:else}
        <EtatVide discret>Aucun dépôt trouvé.</EtatVide>
      {/if}
    {:else}
      <p class="v-note">Cherche un modèle à télécharger avec la recherche en haut de la page. Elle interroge Hugging Face : seuls les mots cherchés et les fichiers téléchargés transitent. Tes discussions ne quittent jamais cet appareil.</p>
    {/if}
  </section>
</div>

<style>
  .ia-page { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--espace-4); padding: var(--espace-4); max-width: 860px; width: 100%; box-sizing: border-box; margin: 0 auto; }
  .ia-page section { display: flex; flex-direction: column; gap: var(--espace-2); }
  .ia-titre { display: flex; align-items: center; gap: 8px; justify-content: space-between; min-width: 0; }
  .ia-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .ia-liste li { display: flex; align-items: center; gap: 10px; padding: 8px 4px; border-bottom: 1px solid var(--trait); min-width: 0; }
  .ia-infos, .ia-depot { display: flex; flex-direction: column; min-width: 0; }
  .ia-estim { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; margin-top: 4px; }
  .ia-estim select { width: auto; padding-block: 2px; }
  .ia-manque { color: var(--danger, var(--rose-fonce)); }
  .ia-depot { border: 0; background: none; padding: 0; text-align: left; font: inherit; color: inherit; cursor: pointer; }
</style>
