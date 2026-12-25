<script lang="ts">
  import { Icon, Bouton } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import type { VoyageResume } from './api'
  import Apercu from './Apercu.svelte'
  import { pointsApercu } from './feuille'
  import { duree, km, periode } from './formats'
  import { horsReseau, voyages } from './voyages.svelte'

  let filtre = $state<'avenir' | 'passes'>('avenir')
  let recherche = $state('')
  let creation = $state(false)
  let erreur = $state('')

  $effect(() => {
    untrack(() => {
      void voyages.chargerListe().catch((e) => { erreur = horsReseau(e) ? 'Pas de réseau : seuls les voyages enregistrés sur cet appareil sont lisibles.' : 'La liste des voyages n’a pas pu être chargée.' })
      void voyages.chargerVehicules().catch(() => {})
    })
  })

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

<div class="voy-page">
  <div class="voy-page-col voy-page-col--large">
    <div class="voy-jours" role="group" aria-label="Filtrer les voyages">
      <button type="button" class="voy-chip" aria-pressed={filtre === 'avenir'} onclick={() => (filtre = 'avenir')}>À venir · {avenir.length}</button>
      <button type="button" class="voy-chip" aria-pressed={filtre === 'passes'} onclick={() => (filtre = 'passes')}>Passés · {passes.length}</button>
    </div>
    {#if erreur}
      <p class="v-note" role="status">{erreur}</p>
      {#if voyages.gardes.length}
        <ul class="voy-gardes">{#each voyages.gardes as g (g.id)}<li><a class="voy-garde" href={hrefs.voyages(g.partage ? 'partage' : 'v', g.id, g.partage ? undefined : 'feuille')}><Icon name="voiture" size={18} />{g.titre}</a></li>{/each}</ul>
      {/if}
    {/if}
    <div class="voy-grille">
      {#each affiches as v (v.id)}
        {@const g = voyages.apercus[v.id]}
        <a class="voy-tuile" href={hrefs.voyages('v', v.id)}>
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
      {/each}
      {#if cherche}
        {#if !affiches.length}<p class="v-note">Aucun voyage ne porte ce nom ici.</p>{/if}
      {:else if filtre === 'avenir'}
        <button type="button" class="voy-tuile voy-tuile--nouveau" disabled={creation} onclick={nouveau}>
          <Icon name="plus" size={28} /><span class="voy-tuile-titre">Préparer un voyage</span><span class="voy-lab">Départ, étapes, nuits : on calcule le reste</span>
        </button>
      {:else if !affiches.length && voyages.listeChargee}
        <p class="v-note">Aucun voyage passé.</p>
      {/if}
    </div>
  </div>
</div>
