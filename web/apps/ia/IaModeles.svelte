<script lang="ts">
  import { Bouton, BoutonIcone, EtatVide, Etiquette, Icon, Segments, confirmer, Attente } from '@plbls/ui-svelte'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { onMount } from 'svelte'
  import { ARCHITECTURES_STRATA, AVIS, CONTEXTES, ESPACE_IA, accompagne, direErreur, estimerModele, etalonnage, familleImage, kilo, memoireContexte, nomLisible, precision, projecteurPar, taille, usageModele, usageSimple, type Depot, type FichierHf, type Genre, type Memoire, type Modele } from './ia'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { hrefs, router } from '../../socle/lib/route.svelte'
  import { appeler, ia, texteErreur } from './ia.svelte'
  import IaErreur from './IaErreur.svelte'
  import IaTravaux from './IaTravaux.svelte'
  import IaStrata from './IaStrata.svelte'

  let { importable }: { importable: boolean } = $props()

  const vues = $derived(ia.vues)
  const genre = $derived(vues.genre)
  let depots = $state<Depot[] | null>(null)
  let depot = $state<string | null>(null)
  let fichiers = $state<FichierHf[] | null>(null)
  let erreur = $state('')
  let importe = $state(false)
  let cherche = $state(false)
  let panne = $state('')

  const strata = $derived(genre === 'texte' && !!ia.etat?.strata?.installe)
  const locaux = $derived(ia.modeles.filter((m) => m.genre === genre && !accompagne(m)))
  const autour = $derived(ia.modeles.filter((m) => m.genre === genre && accompagne(m)))
  const options = $derived([{ valeur: 'texte' as Genre, label: 'Texte et fichiers' }, ...(ia.etat?.images.disponible ? [{ valeur: 'images' as Genre, label: 'Images' }, { valeur: 'loras' as Genre, label: 'Styles' }, { valeur: 'videos' as Genre, label: 'Vidéos' }] : [])])

  const exemple = $derived(genre === 'texte' ? 'Par exemple : gemma 3, qwen3, mistral' : genre === 'loras' ? 'Par exemple : z-image, sdxl' : genre === 'videos' ? 'Par exemple : wan2.2' : 'Par exemple : z-image, qwen image edit, sdxl')

  async function tenter(f: () => Promise<unknown>) {
    erreur = ''
    try {
      await f()
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  async function importer() {
    importe = true
    await tenter(() => ia.importer(genre))
    importe = false
  }

  async function utiliser(fichier: string) {
    if (genre === 'texte') await ia.enregistrerIndex({ ...ia.index, modele: fichier })
    else if (genre === 'images') ia.choisirModeleImage(familleImage(fichier).retouche ? 'retouche' : 'creation', fichier)
    else ia.choisirModeleVideo(fichier)
    router.go(hrefs.space(ESPACE_IA, genre === 'texte' ? 'discussion' : genre))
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
      depots = null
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

  const cible = (f: FichierHf) => ({ libelle: '', depot: depot ?? '', fichier: f })
  const dire = (brut: string) => direErreur(brut)?.texte ?? ''

  completerEntete(() => ({ recherche: { label: 'Rechercher un modèle', placeholder: exemple, valeur: vues.modele, delai: 400, oninput: (v) => (vues.modele = v), onrecherche: (v) => void chercher(v) }, action: importable ? action : undefined }))
</script>

{#snippet action()}<Bouton icone="dossier" occupe={importe} onclick={importer}>Importer un fichier</Bouton>{/snippet}

{#snippet utilisable(m: { fichier: string }, nom: string)}{#if genre !== 'loras'}<Bouton variante="contour" compact aria-label="Utiliser {nom}" onclick={() => tenter(() => utiliser(m.fichier))}>Utiliser</Bouton>{/if}{/snippet}

<div class="ia-page" use:garderPlace={ia.places}>
  {#if options.length > 1}<Segments {options} bind:valeur={vues.genre} label="Type de modèle" onchange={changerGenre} />{/if}
  {#if importe}<p class="v-note" role="status">Copie en cours… Un gros modèle prend quelques minutes.</p>{/if}
  <IaErreur brut={erreur} />
  <IaTravaux prefixe="hf-" />

  {#if !vues.modele.trim()}
  <section>
    <h2 class="side-title">Sur cet appareil</h2>
    {#if locaux.length}
      <ul class="ia-liste">
        {#each locaux as m (m.fichier)}
          {@const nom = ia.nom(m.fichier)}
          {@const mem = memoires[m.fichier]}
          <li>
            <Icon name={genre === 'texte' ? 'bulle' : genre === 'videos' ? 'film' : 'image'} size={18} />
            <div class="grow ia-infos">
              <strong>{nom}</strong>
              <span class="v-note">{[taille(m.taille), usageSimple(m.genre, m.fichier, !!projecteurPar(m.fichier, ia.modeles)), genre === 'texte' && (ia.lent(m) ? 'répond lentement' : ia.index.vitesses?.[m.fichier] && 'répond vite')].filter(Boolean).join(' · ')}</span>
              {#if m.manquantes}<span class="v-note ia-manque">Il en manque un morceau : télécharge-le à nouveau.</span>{/if}
            </div>
            <span class="ia-gestes">
              {#if !m.manquantes}{@render utilisable(m, nom)}{/if}
              <BoutonIcone icone="corbeille" label="Supprimer {nom}" titre="Supprimer" onclick={() => supprimer(m)} />
            </span>
            <details class="ia-technique">
              <summary>Détails techniques</summary>
              <p class="v-note">{m.fichier}</p>
              <p class="v-note">{usageModele(m.genre, m.fichier)}</p>
              {#if mem}
                {@const choisi = ia.reglagesModele(m.fichier).contexte}
                <label class="ia-estim"><span class="v-note">Mémoire de la discussion</span><select class="plbls-input plbls-select" aria-label="Mémoire de la discussion avec {nom}" value={choisi == null ? '' : String(choisi)} onchange={(e) => regler(m, e.currentTarget.value)}>{#each CONTEXTES as c (c)}<option value={c == null ? '' : String(c)} disabled={c != null && !!mem.gabarit.contexte_max && c > mem.gabarit.contexte_max}>{c == null ? 'Automatique' : kilo(c)}</option>{/each}</select></label>
                <p class="v-note" title="Estimation : poids du modèle et cache du contexte, vitesse d’écriture selon la part des poids lue à chaque jeton et la mémoire où elle se trouve, recalée sur les vitesses mesurées dans tes discussions.">{resume(m)}</p>
              {/if}
              {#if strata && !m.manquantes && ARCHITECTURES_STRATA.includes(mem?.gabarit.architecture ?? '')}<Bouton variante="contour" compact disabled={!!ia.journalStrata?.id} onclick={() => tenter(() => ia.preparerStrata(`strata:fichier/${m.fichier}`))}>Lancer avec le moteur Strata</Bouton>{/if}
            </details>
          </li>
        {/each}
      </ul>
    {:else}
      <EtatVide discret>{genre === 'videos' ? 'Aucun modèle de vidéos. Le plus simple : ouvre la page Vidéos, Plbls en télécharge un pour toi.' : genre === 'loras' ? 'Aucun style. Un style change le rendu d’un modèle d’images de la même famille. Tu le choisis ensuite dans les réglages de la page Images.' : genre === 'texte' ? 'Aucun modèle pour discuter. Le plus simple : pose ta question à l’accueil, Plbls télécharge une IA adaptée à cet appareil.' : 'Aucun modèle d’images. Le plus simple : ouvre la page Images, Plbls en télécharge un pour toi.'}</EtatVide>
    {/if}
    {#if autour.length}
      <details class="ia-technique">
        <summary>Fichiers d’accompagnement ({autour.length})</summary>
        <ul class="ia-liste">
          {#each autour as m (m.fichier)}
            <li>
              <Icon name="file" size={18} />
              <div class="grow ia-infos"><strong>{ia.nom(m.fichier)}</strong><span class="v-note">{taille(m.taille)} · {usageModele(m.genre, m.fichier)}</span></div>
              <BoutonIcone icone="corbeille" label="Supprimer {ia.nom(m.fichier)}" titre="Supprimer" onclick={() => supprimer(m)} />
            </li>
          {/each}
        </ul>
      </details>
    {/if}
  </section>

  {#if strata}<IaStrata {tenter} />{/if}
  {/if}

  <section>
    <h2 class="side-title">Modèles en ligne</h2>
    {#if !depot && (cherche || panne)}
      <Attente erreur={dire(panne)} reessayer={() => chercher(vues.modele)} texte="Recherche…" />
    {:else if depot}
      <div class="ia-titre"><Bouton variante="discret" compact icone="gauche" onclick={() => { depot = null; fichiers = null; panne = '' }}>Résultats</Bouton><strong class="ia-nom-depot">{nomLisible(depot.split('/').pop() ?? depot)}</strong></div>
      {#if !fichiers}
        <Attente erreur={dire(panne)} reessayer={() => ouvrir(depot!)} texte="Lecture des fichiers…" />
      {:else if !fichiers.length}
        <EtatVide discret>Rien ici ne marche avec Plbls. Essaie un autre résultat.</EtatVide>
      {:else}
        {#if genre === 'texte'}<p class="v-note">C’est la même IA en plusieurs tailles. Prends la plus grande qui « Tourne bien ».{fichiers.some((f) => f.projecteur) ? ' Pour qu’elle lise les photos, ajoute aussi « Lecture des photos ».' : ''}</p>
        {:else if genre === 'videos'}<p class="v-note">Le plus simple reste les modèles conseillés, dans les réglages de la page Vidéos : les autres peuvent ne pas marcher.</p>
        {:else if genre === 'loras'}<p class="v-note">Un style ne marche qu’avec un modèle d’images de la même famille.</p>
        {:else}<p class="v-note">Ce qui manque au modèle pour marcher se télécharge ensuite depuis la page Images.</p>{/if}
        <ul class="ia-liste">
          {#each fichiers as f (f.chemin)}
            {@const local = `${depot.replace('/', '__')}--${f.chemin.split('/').pop()}`}
            {@const nom = f.projecteur ? 'Lecture des photos' : nomLisible(local)}
            <li>
              <Icon name={f.projecteur ? 'oeil' : 'file'} size={18} />
              <div class="grow ia-infos"><strong>{nom}</strong><span class="v-note">{[taille(f.taille), !f.projecteur && precision(f.chemin), (f.projecteur || genre !== 'texte') && usageSimple(genre, local)].filter(Boolean).join(' · ')}</span>{#if f.avis && f.avis !== 'fluide'}<span class="v-note">{AVIS[f.avis].detail}</span>{/if}</div>
              <span class="ia-gestes">
                {#if f.avis}<Etiquette ton={AVIS[f.avis].ton} titre={AVIS[f.avis].detail}>{AVIS[f.avis].texte}</Etiquette>{/if}
                {#if ia.present(cible(f))}{#if accompagne({ genre, fichier: local, projecteur: f.projecteur }) || genre === 'loras'}<span class="v-tag">Téléchargé</span>{:else}{@render utilisable({ fichier: local }, nom)}{/if}
                {:else}<Bouton variante="contour" compact icone="telecharge" disabled={ia.enRoute(cible(f))} onclick={() => tenter(() => ia.telecharger(genre, depot ?? '', f))}>Télécharger</Bouton>{/if}
              </span>
            </li>
          {/each}
        </ul>
        <details class="ia-technique">
          <summary>Détails techniques</summary>
          <p class="v-note">Publié par {depot} sur Hugging Face.</p>
          <ul class="ia-technique-liste">{#each fichiers as f (f.chemin)}<li class="v-note">{f.chemin} · {taille(f.taille)}{(f.parties ?? 1) > 1 ? ` · en ${f.parties} parties` : ''} · {usageModele(genre, `${depot}--${f.chemin}`)}</li>{/each}</ul>
        </details>
      {/if}
    {:else if depots}
      {#if depots.length}
        <ul class="ia-liste">
          {#each depots as d (d.id)}
            <li>
              <button class="ia-depot grow" onclick={() => ouvrir(d.id)}><strong>{nomLisible(d.id.split('/').pop() ?? d.id)}</strong><span class="v-note">par {d.id.split('/')[0]} · {d.telechargements.toLocaleString('fr-FR')} téléchargements</span></button>
              <Icon name="droite" size={16} />
            </li>
          {/each}
        </ul>
      {:else}
        <EtatVide discret>Aucun modèle à ce nom.</EtatVide>
      {/if}
    {:else}
      <p class="v-note">Cherche un modèle à télécharger avec la recherche en haut de la page. Seuls les mots cherchés partent sur internet : tes discussions ne quittent jamais cet appareil.</p>
    {/if}
  </section>
</div>

<style>
  .ia-page { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--espace-4); padding: var(--espace-4); max-width: 860px; width: 100%; box-sizing: border-box; margin: 0 auto; }
  .ia-page section { display: flex; flex-direction: column; gap: var(--espace-2); }
  .ia-titre { display: flex; align-items: center; gap: 8px; justify-content: space-between; min-width: 0; }
  .ia-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .ia-liste li { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; padding: 10px 4px; border-bottom: 1px solid var(--trait); min-width: 0; }
  .ia-liste li > .ia-technique { flex-basis: 100%; margin: -6px 0 -6px 24px; color: var(--gris); }
  .ia-liste li > .ia-technique summary { font-weight: 500; }
  .ia-infos, .ia-depot { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex-basis: 200px; overflow-wrap: anywhere; }
  .ia-nom-depot { margin-right: auto; min-width: 0; overflow-wrap: anywhere; }
  .ia-gestes { display: flex; align-items: center; gap: 8px; margin-left: auto; }
  .ia-technique-liste { margin: 8px 0 0; padding-left: 20px; overflow-wrap: anywhere; }
  .ia-page > :global(*) { flex: none; }
  .ia-estim { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; margin-top: 4px; }
  .ia-estim select { width: auto; }
  .ia-manque { color: var(--danger, var(--rose-fonce)); }
  .ia-depot { border: 0; background: none; padding: 0; text-align: left; font: inherit; color: inherit; cursor: pointer; min-height: var(--cible); justify-content: center; }
  @media (max-width: 620px) {
    .ia-liste li > .ia-infos { flex-basis: calc(100% - 28px); }
  }
</style>
