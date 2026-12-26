<script lang="ts">
  import { Alerte, Attente, BarreActions, Bouton, BoutonIcone, confirmer, ctx, EtatVide, Icon, type MenuItem, menuFrom, Modal, saisir, Squelette, surcoucheOuverte } from '@plbls/ui-svelte'
  import { tick, untrack } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import Entete from '../../../../web/estompe/src/components/Entete.svelte'
  import VideoPlayer from '../../../../web/estompe/src/blocks/videos/VideoPlayer.svelte'
  import { garderPlace } from '../../../../web/estompe/src/lib/place.svelte'
  import { hrefs, router } from '../../../../web/estompe/src/lib/route.svelte'
  import { touchesLisibles } from '../../../../web/estompe/src/lib/touches'
  import { notify } from '../../../../web/estompe/src/lib/ui'
  import { chargerProjets, choisirDossier, editeur, ouvrirEditeur, revenirAuDossier, suivreAdresse } from './montage.svelte'
  import ReplayEditeur from './ReplayEditeur.svelte'
  import ReplayEnvoi from './ReplayEnvoi.svelte'
  import ReplayMontages from './ReplayMontages.svelte'
  import ReplayTravaux from './ReplayTravaux.svelte'
  import SettingsReplay from './SettingsReplay.svelte'
  import {
    clipsALiberer, detailsClip, dureeClip, dureeEnMots, ESPACE, jeuDe, montagesTouches, nomComplet, nomDonne, nomDossier, PAGE_MONTAGES, PAGE_REGLAGES, partUtilisee, PLACE_BIENTOT, plageClips, raccourciPris, sousTitreClip, taille, titreNom,
    trierClips, trouverClips, type Clip,
  } from './replay'
  import { chargerClips, chargerMateriel, ouvrirDossier, proposerEnvoi, refusNom, regler, renommerClip, replay, supprimerClips, texteErreur, urlFichier } from './replay.svelte'

  let { section }: { section?: string } = $props()

  void chargerClips()
  void chargerProjets()
  if (!replay.dispo) void chargerMateriel()

  const montage = $derived(router.parametre('montage'))
  $effect(() => { const id = montage; untrack(() => suivreAdresse(id)) })
  const enMontage = $derived(!!montage && editeur.id === montage)

  const recherche = $derived(router.parametre('q'))
  const clips = $derived(trouverClips(trierClips(replay.clips, section), recherche))
  const r = $derived(replay.reglages)
  const s = $derived(replay.stockage)
  const incapable = $derived(replay.dispo?.disponible === false)
  let lu = $state<Clip | null>(null)
  let illisible = $state(false)
  let sansVignette = $state<Record<string, boolean>>({})
  let grille = $state<HTMLElement>()

  const choisis = new SvelteSet<string>()
  const selection = $derived(clips.filter((c) => choisis.has(c.chemin)))
  let ancre = ''
  function choisir(c: Clip, e: MouseEvent) {
    const oui = !choisis.has(c.chemin)
    for (const chemin of e.shiftKey && ancre ? plageClips(clips.map((x) => x.chemin), ancre, c.chemin) : [c.chemin]) {
      if (oui || e.shiftKey) choisis.add(chemin)
      else choisis.delete(chemin)
    }
    ancre = c.chemin
  }
  const poids = (l: Clip[]) => taille(l.reduce((t, c) => t + c.tailleOctets, 0))

  const renommer = (c: Clip) => saisir({ titre: 'Renommer le clip', action: 'Renommer', saisie: { label: 'Nom du clip', valeur: nomDonne(c.nom), verifier: async (nom) => {
    if (!nom.trim() || nom.trim() === c.nom) return ''
    return renommerClip(c, nom).then(() => '', refusNom)
  } } })
  async function supprimer(liste: Clip[]) {
    const [n, touches] = [liste.length, montagesTouches(liste, editeur.projets)]
    const oui = await confirmer(n > 1
      ? { titre: `Supprimer ces ${n} clips ?`, message: `${poids(liste)} seront libérés. Les fichiers sont effacés du disque pour de bon.${touches}`, action: `Supprimer ${n} clips`, destructif: true }
      : { titre: 'Supprimer ce clip ?', message: `« ${nomComplet(liste[0])} » (${poids(liste)}) sera effacé du disque pour de bon.${touches}`, action: 'Supprimer', destructif: true })
    if (!oui) return
    try {
      await supprimerClips(liste.map((c) => c.chemin))
      choisis.clear()
    } catch (e) { notify.fail(texteErreur(e)); void chargerClips() }
  }
  async function liberer() {
    if (!s) return
    choisis.clear()
    for (const c of clipsALiberer(replay.clips, s)) choisis.add(c.chemin)
    if (section || recherche) router.go(hrefs.space(ESPACE))
    await tick()
    grille?.querySelector('.choisi')?.scrollIntoView({ block: 'center' })
  }

  const envoyer = (c: Clip) => proposerEnvoi({ nom: nomComplet(c), clip: c })
  const raccourcir = (c: Clip) => void ouvrirEditeur(c)
  const menu = (c: Clip): MenuItem[] => [
    { label: 'Envoyer', run: () => envoyer(c) }, { label: 'Raccourcir', run: () => raccourcir(c) },
    { label: 'Renommer', sep: true, run: () => void renommer(c) }, { label: 'Supprimer', danger: true, run: () => void supprimer([c]) },
  ]
  const lire = (c: Clip) => { illisible = false; lu = c }
  const viserLecture = (n: HTMLElement) => n.querySelector<HTMLElement>('.lecteur-barre button, .rg-illisible > button')?.focus({ preventScroll: true })
  const quitterPour = (faire: (c: Clip) => void) => { const c = lu; lu = null; if (c) faire(c) }
  $effect(() => {
    const demande = replay.clips.find((c) => c.chemin === replay.aLire)
    if (demande) { replay.aLire = ''; lire(demande) }
  })
  function clavier(e: KeyboardEvent) {
    if (e.key === 'Escape' && !e.defaultPrevented && selection.length && !surcoucheOuverte()) { e.preventDefault(); choisis.clear() }
  }
  const versReglages = () => router.go(hrefs.space(ESPACE, PAGE_REGLAGES))
</script>

<svelte:window onkeydown={clavier} />

{#if enMontage}<Entete titre="Montage" />
{:else if section === PAGE_REGLAGES}<Entete titre="Réglages des clips" />
{:else if section === PAGE_MONTAGES}<Entete titre="Montages en cours" />
{:else}<Entete titre={section ?? 'Tous les clips'} recherche={{ label: 'Rechercher un clip', placeholder: 'Nom, jeu ou date', valeur: recherche, oninput: (q) => router.regler({ q }) }} />{/if}

{#if enMontage}
  {#key editeur.id}<ReplayEditeur />{/key}
{:else if section === PAGE_REGLAGES}
  <div class="p-corps rg-reglages" use:garderPlace><SettingsReplay /></div>
{:else if section === PAGE_MONTAGES}
  <ReplayMontages />
{:else}
  <div class="rg-page" use:garderPlace>
    {#if r.actif && replay.raccourciRefuse}
      <Alerte ton="danger">{raccourciPris(r.raccourci)}{#snippet action()}<Bouton variante="contour" compact onclick={versReglages}>Choisir un autre raccourci</Bouton>{/snippet}</Alerte>
    {/if}
    {#if s && (s.depasse || partUtilisee(s) >= PLACE_BIENTOT) && replay.clips.length}
      <Alerte ton="attention">
        {s.depasse ? 'Plus de place : aucun nouveau clip n’est enregistré. Rien n’est supprimé sans ton accord.' : `Bientôt plus de place : ${taille(s.utiliseOctets)} sur ${taille(s.quotaOctets)}.`}
        {#snippet action()}<Bouton variante="contour" compact onclick={liberer}>Faire de la place</Bouton>{/snippet}
      </Alerte>
    {/if}
    {#if !replay.clipsLus}
      <Attente titre="Le dossier de tes clips est introuvable" erreur={replay.erreurClips} reessayer={chargerClips}>
        <div class="rg-lecture-clips" role="status">
          <span class="v-note">Lecture de tes clips…</span>
          <div class="rg-grille" aria-hidden="true">{#each { length: 6 }, i (i)}<Squelette forme="bloc" hauteur="150px" />{/each}</div>
        </div>
        {#snippet action()}<Bouton variante="contour" icone="dossier" onclick={choisirDossier}>Choisir un dossier</Bouton>{/snippet}
      </Attente>
    {:else if clips.length}
      <ul class="rg-grille" class:choix={selection.length > 0} bind:this={grille}>
        {#each clips as c (c.chemin)}
          {@const nom = nomComplet(c)}
          {@const pris = choisis.has(c.chemin)}
          <li class="rg-clip" class:choisi={pris} use:ctx={() => menu(c)}>
            <button class="rg-vignette" onclick={(e) => (selection.length || e.shiftKey || e.ctrlKey ? choisir(c, e) : lire(c))} aria-label="Lire {nom}">
              {#if c.vignette && !sansVignette[c.chemin]}<img src={urlFichier(c.vignette)} alt="" loading="lazy" onerror={() => (sansVignette[c.chemin] = true)} />{:else}<Icon name="film" size={32} />{/if}
              <span class="rg-lecture" aria-hidden="true"><Icon name="lecture" size={22} /></span>
              {#if c.dureeS}<span class="rg-duree v-mono">{dureeClip(c.dureeS)}</span>{/if}
            </button>
            <button class="rg-coche" class:on={pris} aria-pressed={pris} aria-label="Choisir {nom}" title="Choisir (Maj + clic pour en prendre plusieurs)" onclick={(e) => choisir(c, e)}><Icon name="ok" size={14} /></button>
            <div class="rg-infos">
              <div class="rg-textes">
                <strong class="v-ell" title={titreNom(c.nom)}>{titreNom(c.nom)}</strong>
                <span class="v-note v-ell" title={sousTitreClip(c)}>{sousTitreClip(c)}</span>
                {#if c.origine}<span class="v-note v-ell" title="Montage d’après {titreNom(c.origine)}">Montage d’après {titreNom(c.origine)}</span>{/if}
                <span class="v-note v-ell">{detailsClip(c, r.resolution)}</span>
              </div>
              <BoutonIcone icone="more" label="Actions de {nom}" titre="Renommer, supprimer" onclick={(e) => menuFrom(e.currentTarget, menu(c))} />
            </div>
            <div class="rg-actions">
              <Bouton variante="contour" compact icone="envoi" aria-label="Envoyer {nom}" onclick={() => envoyer(c)}>Envoyer</Bouton>
              <Bouton variante="contour" compact icone="ciseaux" aria-label="Raccourcir {nom}" onclick={() => raccourcir(c)}>Raccourcir</Bouton>
            </div>
          </li>
        {/each}
      </ul>
      {#if selection.length}
        <BarreActions message="{selection.length} clip{selection.length > 1 ? 's' : ''}, {poids(selection)}">
          <Bouton variante="contour" onclick={() => choisis.clear()}>Annuler</Bouton>
          <Bouton danger icone="corbeille" onclick={() => void supprimer(selection)}>Supprimer</Bouton>
        </BarreActions>
      {/if}
    {:else if recherche.trim()}
      <EtatVide icone="cherche" titre="Aucun clip trouvé" texte="Essaie un autre nom, un autre jeu ou une autre date." />
    {:else if section}
      <EtatVide icone="clap" titre="Aucun clip pour ce jeu" />
    {:else}
      <div class="rg-vide">
        <EtatVide icone="clap" titre={incapable ? 'Ton PC ne peut pas enregistrer de clips.' : r.actif ? 'Tes clips arriveront ici' : 'Garde les dernières secondes de ta partie'}>
          {#if incapable}Il faut une carte graphique capable d’enregistrer pendant que tu joues.
          {:else if r.actif}{#if replay.raccourciRefuse}Choisis d’abord un autre raccourci.{:else}En jeu, appuie sur <kbd class="v-kbd">{touchesLisibles(r.raccourci)}</kbd> : {dureeEnMots(r.dureeS)} sont gardées ici, prêtes à être envoyées.{/if}
          {:else}Un raccourci (<kbd class="v-kbd">{touchesLisibles(r.raccourci)}</kbd>), et le clip est ici, prêt à être envoyé. Rien n’est enregistré tant que tu n’appuies pas.{/if}
          {#snippet action()}{#if !incapable && !r.actif}<Bouton onclick={() => regler({ actif: true })}>Activer les clips</Bouton>{/if}{/snippet}
        </EtatVide>
        {#if r.dossierPrecedent !== undefined}
          <Alerte icone="dossier">Tes anciens clips sont dans {nomDossier(r.dossierPrecedent)}.{#snippet action()}<Bouton variante="contour" compact onclick={revenirAuDossier}>Revenir à ce dossier</Bouton>{/snippet}</Alerte>
        {/if}
      </div>
    {/if}
  </div>
{/if}
<ReplayTravaux />

{#if lu}
  <Modal title={nomComplet(lu)} wide onclose={() => (lu = null)}>
    {#if illisible}
      <div class="rg-illisible" use:viserLecture>
        <Alerte ton="danger" titre="Plbls ne sait pas lire ce clip">{lu.codec === 'hevc' ? 'Ouvre le dossier pour le regarder avec un autre lecteur. Si tu l’envoies, une copie lisible par tout le monde part à sa place.' : 'Ouvre le dossier pour le regarder avec un autre lecteur.'}</Alerte>
        <Bouton variante="contour" icone="external" onclick={ouvrirDossier}>Ouvrir le dossier</Bouton>
      </div>
    {:else}
      {#key lu.chemin}<div class="rg-lu" use:viserLecture><VideoPlayer src={urlFichier(lu.chemin)} autoplay onerror={() => (illisible = true)} /></div>{/key}
    {/if}
    {#snippet pied()}
      <Bouton variante="contour" icone="ciseaux" onclick={() => quitterPour(raccourcir)}>Raccourcir</Bouton>
      <Bouton icone="envoi" onclick={() => quitterPour(envoyer)}>Envoyer</Bouton>
    {/snippet}
  </Modal>
{/if}
{#if replay.aEnvoyer}
  {#key replay.aEnvoyer}<ReplayEnvoi envoi={replay.aEnvoyer} onclose={() => (replay.aEnvoyer = null)} />{/key}
{/if}

<style>
  .rg-page { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: 16px; padding: 24px; scrollbar-width: thin; }
  .rg-reglages { flex: 1; min-height: 0; overflow: hidden auto; display: flex; flex-direction: column; gap: 28px; padding: 24px 40px 48px; scrollbar-width: thin; }
  .rg-page > :global(.v-alert) { flex: none; align-items: center; margin: 0; }
  .rg-lecture-clips { display: flex; flex-direction: column; gap: 16px; width: 100%; }
  .rg-grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 16px; margin: 0; padding: 0; list-style: none; }
  .rg-clip { position: relative; display: flex; flex-direction: column; min-width: 0; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); overflow: hidden; }
  .rg-clip.choisi { box-shadow: 0 0 0 3px var(--rose-fonce); }
  .rg-vignette { position: relative; display: grid; place-items: center; aspect-ratio: 16 / 9; padding: 0; border: 0; background: var(--papier-2); color: var(--gris); cursor: pointer; }
  .rg-vignette img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .rg-vignette:focus-visible { outline: none; }
  .rg-vignette:focus-visible::after { content: ''; position: absolute; inset: 0; border-radius: var(--r-l) var(--r-l) 0 0; box-shadow: inset 0 0 0 3px var(--rose-fonce), inset 0 0 0 5px #fff; }
  .rg-lecture { position: absolute; display: grid; place-items: center; width: 44px; height: 44px; border-radius: 50%; background: rgb(0 0 0 / 55%); color: #fff; opacity: 0; transition: opacity var(--d) var(--sortie); }
  .rg-grille:not(.choix) :is(.rg-vignette:hover, .rg-vignette:focus-visible) .rg-lecture { opacity: 1; }
  .rg-duree { position: absolute; right: 8px; bottom: 8px; padding: 2px 6px; border-radius: var(--r-xs); background: rgb(0 0 0 / 70%); color: #fff; font-size: 12px; }
  .rg-coche { position: absolute; top: 8px; left: 8px; display: grid; place-items: center; width: 28px; height: 28px; padding: 0; border: 2px solid #fff; border-radius: 50%; background: rgb(0 0 0 / 45%); color: transparent; opacity: 0; cursor: pointer; transition: opacity var(--d) var(--sortie); }
  .rg-coche.on { border-color: var(--rose); background: var(--rose); color: var(--encre); }
  .rg-clip:hover .rg-coche, .rg-coche:focus-visible, .choix .rg-coche { opacity: 1; }
  .rg-coche:focus-visible { outline: none; box-shadow: 0 0 0 2px #fff, 0 0 0 5px var(--rose-fonce); }
  @media (hover: none) { .rg-coche { opacity: 1; } }
  .rg-infos { display: flex; align-items: flex-start; gap: 4px; min-width: 0; padding: 12px 8px 4px 14px; }
  .rg-textes { display: flex; flex: 1; flex-direction: column; gap: 2px; min-width: 0; }
  .rg-actions { display: flex; gap: 6px; margin-top: auto; padding: 6px 14px 14px; }
  .rg-actions :global(.plbls-button) { flex: 1; }
  .rg-vide { display: flex; flex: 1; flex-direction: column; justify-content: center; gap: 16px; width: 100%; max-width: 560px; margin: 0 auto; }
  :global(plbls-modal[data-wide]:has(.rg-lu, .rg-illisible) .plbls-modal__corps) { height: auto; }
  .rg-lu :global(video) { max-height: calc(100dvh - 240px); }
  .rg-illisible { display: flex; flex-direction: column; align-items: flex-start; gap: 12px; }
  .rg-illisible :global(.v-alert) { margin: 0; align-self: stretch; }
</style>
