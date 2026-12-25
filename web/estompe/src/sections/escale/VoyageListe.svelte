<script lang="ts">
  import { Attente, Icon, Bouton, BoutonIcone, Modal, ctx, menuFrom, type MenuItem } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import { voyagesApi, type Voyage, type VoyageResume } from './api'
  import Apercu from './Apercu.svelte'
  import VoyageEnvoi from './VoyageEnvoi.svelte'
  import { confirmerSuppression, demanderTitre } from './dialogues'
  import { pointsApercu } from './feuille'
  import { duree, km, periode } from './formats'
  import { voyages } from './voyages.svelte'

  const filtre = $derived(router.parametre('filtre') === 'passes' ? 'passes' : 'avenir')
  let recherche = $state('')
  let creation = $state(false)
  let erreur = $state('')
  let aPartager = $state.raw<Voyage | null>(null)

  $effect(() => {
    untrack(() => {
      void lire()
      void voyages.chargerVehicules().catch(() => {})
    })
  })

  async function lire() {
    try {
      await voyages.chargerListe()
      erreur = ''
    } catch {
      const suite = voyages.gardes.length ? 'Ceux gardés sur cet appareil restent lisibles.' : 'Rien n’est effacé.'
      erreur = !navigator.onLine ? `Tu n’as pas de réseau. ${suite}` : `Voyages ne répond pas. ${suite}`
    }
  }

  const JOUR = 86_400_000
  const fin = (v: VoyageResume) => (v.depart_at ? Date.parse(v.depart_at) + Math.max(0, (v.resume?.jours ?? 1) - 1) * JOUR : null)
  const passe = (v: VoyageResume) => { const f = fin(v); return f !== null && f < Date.now() - JOUR }
  const cherche = $derived(recherche.trim().toLowerCase())
  const trouves = $derived(voyages.liste.filter((v) => v.titre.toLowerCase().includes(cherche)))
  const avenir = $derived(trouves.filter((v) => !passe(v)))
  const passes = $derived(trouves.filter(passe))
  const affiches = $derived(filtre === 'avenir' ? avenir : passes)
  const horsLigne = $derived(new Set(voyages.gardes.map((g) => g.id)))

  function etat(v: VoyageResume): string {
    const g = voyages.apercus[v.id]
    const nuits = g ? g.etapes.filter((e) => e.type === 'nuit' && !e.fixee).length : 0
    if (!v.resume) return 'Brouillon'
    if (nuits) return `Nuits à choisir : ${nuits}`
    return horsLigne.has(v.id) ? 'Prêt · hors ligne' : 'Prêt'
  }

  const essayer = (faire: () => Promise<unknown>, echec: string) => faire().catch((e) => notify.error(e, echec))
  const partager = (v: VoyageResume) => essayer(async () => { aPartager = await voyagesApi.lire(v.id) }, 'Le voyage n’a pas pu être lu')
  async function renommer(v: VoyageResume) {
    const titre = await demanderTitre(v.titre)
    if (titre) await essayer(() => voyages.renommer(v.id, titre), 'Le voyage n’a pas pu être renommé')
  }
  async function supprimer(v: VoyageResume) {
    if (await confirmerSuppression(v.titre)) await essayer(() => voyages.supprimer(v.id), 'Le voyage n’a pas pu être supprimé')
  }
  const menu = (v: VoyageResume): MenuItem[] => [
    { label: 'Ouvrir', run: () => router.go(hrefs.voyages('v', v.id)) },
    { label: 'Partager', run: () => void partager(v) },
    { label: 'Renommer', run: () => void renommer(v) },
    { label: 'Supprimer', run: () => void supprimer(v), danger: true, sep: true },
  ]

  async function nouveau() {
    creation = true
    try {
      const v = await voyages.creer('Nouveau voyage')
      router.go(hrefs.voyages('v', v.id))
    } catch (e) {
      notify.error(e, 'Le voyage n’a pas pu être créé')
    } finally {
      creation = false
    }
  }

  completerEntete(() => ({ recherche: { label: 'Rechercher un voyage', valeur: recherche, oninput: (v) => (recherche = v) }, action }))
</script>

{#snippet action()}<Bouton disabled={creation} onclick={nouveau}><Icon name="plus" size={16} />Nouveau voyage</Bouton>{/snippet}

<div class="voy-page" use:garderPlace>
  <div class="voy-page-col voy-page-col--large">
    <div class="voy-jours" role="group" aria-label="Filtrer les voyages">
      <button type="button" class="voy-chip" aria-pressed={filtre === 'avenir'} onclick={() => router.regler({ filtre: '' })}>À venir{voyages.listeChargee ? ` · ${avenir.length}` : ''}</button>
      <button type="button" class="voy-chip" aria-pressed={filtre === 'passes'} onclick={() => router.regler({ filtre: 'passes' })}>Passés{voyages.listeChargee ? ` · ${passes.length}` : ''}</button>
    </div>
    {#if erreur || !voyages.listeChargee}
      <Attente {erreur} reessayer={lire} texte="Lecture de tes voyages…" />
      {#if erreur && voyages.gardes.length}
        <ul class="voy-gardes">{#each voyages.gardes as g (g.id)}<li><a class="voy-garde" href={hrefs.voyages(g.partage ? 'partage' : 'v', g.id, g.partage ? undefined : 'feuille')}><Icon name="voiture" size={18} />{g.titre}</a></li>{/each}</ul>
      {/if}
    {/if}
    {#if voyages.listeChargee}
    <div class="voy-grille">
      {#each affiches as v (v.id)}
        {@const g = voyages.apercus[v.id]}
        <div class="voy-tuile-cadre">
        <a class="voy-tuile" href={hrefs.voyages('v', v.id)} use:ctx={() => menu(v)}>
          <div class="voy-tuile-apercu">
            {#if g?.calcul}<Apercu trace={g.calcul.apercu} points={pointsApercu(g)} label="Aperçu de l’itinéraire {v.titre}" />{:else}<span class="voy-tuile-vide" aria-hidden="true"><Icon name="voiture" size={40} /></span>{/if}
          </div>
          <div class="voy-tuile-corps">
            <p class="voy-lab">{v.depart_at ? periode(v.depart_at, new Date(fin(v) ?? Date.parse(v.depart_at)).toISOString()) : 'Date à fixer'}</p>
            <p class="voy-tuile-titre">{v.titre}</p>
            <p class="voy-tuile-pied">
              <span>{v.resume ? `${km(v.resume.distance_m)} · ${v.resume.jours} jour${v.resume.jours > 1 ? 's' : ''} · ${duree(v.resume.duree_conduite_s)}` : 'Itinéraire à calculer'}</span>
              <span class="voy-badge">{etat(v)}</span>
            </p>
          </div>
        </a>
        <BoutonIcone icone="more" label="Actions de « {v.titre} »" class="v-survol voy-tuile-plus" aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, menu(v))} />
        </div>
      {/each}
      {#if cherche}
        {#if !affiches.length}<p class="v-note">Aucun voyage ne porte ce nom ici.</p>{/if}
      {:else if filtre === 'avenir'}
        <button type="button" class="voy-tuile voy-tuile--nouveau" disabled={creation} onclick={nouveau}>
          <Icon name="plus" size={28} /><span class="voy-tuile-titre">Préparer un voyage</span><span class="voy-lab">Départ, étapes, nuits : on calcule le reste</span>
        </button>
      {:else if !affiches.length}
        <p class="v-note">Aucun voyage passé.</p>
      {/if}
    </div>
    {/if}
  </div>
</div>
{#if aPartager}<Modal title="Partager dans un message" wide onclose={() => (aPartager = null)}><VoyageEnvoi voyage={aPartager} onsent={() => (aPartager = null)} /></Modal>{/if}
