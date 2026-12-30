<script lang="ts">
  import { Attente, Icon, Modal, Bouton, Etiquette } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import PersonneCompte from '../../socle/components/PersonneCompte.svelte'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { ApiError } from '../../socle/http'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import FeuilleBas from './FeuilleBas.svelte'
  import { hrefVoyages } from './adresses'
  import { messageOf } from '../../socle/lib/ui'
  import type { VoyagePartage } from './api'
  import Carte, { type Marqueur } from './Carte.svelte'
  import ExportGps from './ExportGps.svelte'
  import FeuilleDeRoute from './FeuilleDeRoute.svelte'
  import { feuilleDeRoute } from './feuille'
  import { duree, km } from './formats'
  import { decoderPolyline6 } from './polyline'
  import { voyages } from './voyages.svelte'

  let { id, message }: { id: string; message: string } = $props()

  let voyage = $state.raw<VoyagePartage | null>(null)
  let erreur = $state('')
  let absent = $state('')
  let feuille = $state(false)
  let gps = $state(false)
  let carte = $state<ReturnType<typeof Carte>>()

  $effect(() => {
    void `${id}:${message}`
    voyage = null
    erreur = ''
    absent = message ? '' : 'Ce lien est incomplet. Ouvre le voyage depuis le message où il a été partagé.'
    if (message) untrack(() => void lire())
  })

  async function lire() {
    const cle = `${id}:${message}`
    try {
      const lu = await voyages.partage(id, message)
      if (cle === `${id}:${message}`) { voyage = lu; erreur = '' }
    } catch (e) {
      if (cle !== `${id}:${message}`) return
      if (e instanceof ApiError && (e.status === 403 || e.status === 404)) absent = 'Ce voyage n’est pas ou plus partagé avec toi.'
      else erreur = messageOf(e, 'Voyages ne répond pas. Le voyage n’est pas effacé.')
    }
  }

  const f = $derived(voyage ? feuilleDeRoute(voyage) : null)
  const jours = $derived(voyage?.calcul?.jours ?? [])
  const marqueurs = $derived<Marqueur[]>(jours.flatMap((j, i) => [
    ...(i ? [] : [{ id: j.depart.etape_id, lat: j.depart.lat, lon: j.depart.lon, genre: 'depart' as const, nom: j.depart.nom }]),
    ...j.passages.map((p) => ({ id: p.etape_id, lat: p.lat, lon: p.lon, genre: p.type, nom: p.nom })),
    j.nuit ? { id: j.nuit.etape_id, lat: j.nuit.lat, lon: j.nuit.lon, genre: 'nuit' as const, nom: j.nuit.hebergement?.nom || j.arrivee.nom } : { id: j.arrivee.etape_id, lat: j.arrivee.lat, lon: j.arrivee.lon, genre: 'destination' as const, nom: j.arrivee.nom },
  ]))
  let cadre = ''
  $effect(() => {
    if (!carte || !voyage?.calcul || cadre === voyage.id) return
    cadre = voyage.id
    carte.cadrer(decoderPolyline6(voyage.calcul.apercu))
  })

  completerEntete(() => (voyage && feuille
    ? { titre: 'Feuille de route', retour: { label: 'Retour au voyage', onclick: () => (feuille = false) }, action: imprimer }
    : { titre: voyage?.titre ?? 'Voyage partagé', detail: f?.periode || undefined, retour: { label: 'Mes voyages', href: hrefVoyages() } }))
</script>

{#snippet imprimer()}<Bouton onclick={() => window.print()}><Icon name="telecharge" size={16} />Imprimer</Bouton>{/snippet}

{#if absent || erreur}
  <div class="voy-page" use:garderPlace><div class="voy-page-col">{#if absent}<p class="v-note" role="alert">{absent}</p>{:else}<Attente titre="Ce voyage ne s’ouvre pas" {erreur} reessayer={lire} />{/if}</div></div>
{:else if voyage && feuille}
  <div class="voy-page" use:garderPlace><div class="voy-page-col voy-page-col--large">
    <FeuilleDeRoute {voyage} />
  </div></div>
{:else}
  <div class="voy-editeur voy-editeur--lecture">
    <Carte bind:this={carte} traces={jours.map((j) => ({ geometrie: j.geometrie, actif: true }))} {marqueurs} label="Carte de l’itinéraire partagé {voyage?.titre ?? ''}" />
    <FeuilleBas label="Voyage partagé" occupe={!voyage}>
      {#if !voyage || !f}
        <Attente texte="Lecture du voyage…" reessayer={lire} />
      {:else}
        <div class="voy-partage-tete">
          <span class="grow">Partagé par <strong><PersonneCompte sub={voyage.proprietaire.id} nom={voyage.proprietaire.pseudo} /></strong></span>
          <Etiquette>lecture seule</Etiquette>
        </div>
        {#if voyage.calcul}<p class="voy-resume">{km(voyage.calcul.totaux.distance_m)} · {duree(voyage.calcul.totaux.duree_conduite_s)} de route · {f.couts.at(-1)?.valeur}</p>{/if}
        {#each f.jours as j (j.index)}
          <h2 class="voy-lab voy-partage-jour">{j.titre.split(' · ')[0]}</h2>
          <ol class="voy-etapes voy-etapes--lecture">
            {#each j.lignes.filter((l) => l.genre !== 'pause' && l.genre !== 'plein') as l, k (k)}
              <li class="voy-etape"><span class="voy-etape-pastille voy-etape-pastille--{l.genre === 'arrivee' ? 'destination' : l.genre}" aria-hidden="true"></span><span class="voy-etape-texte"><span class="voy-etape-nom">{l.titre}</span><span class="voy-lab">{l.detail.split(' · ')[0]}</span></span><span class="voy-heure">{l.heure}</span></li>
            {/each}
          </ol>
        {/each}
        {#if f.couts.length}
          <dl class="voy-partage-couts">{#each f.couts as c (c.label)}<div class:voy-partage-total={c.label === 'Total'}><dt>{c.label}</dt><dd>{c.valeur}</dd></div>{/each}</dl>
        {/if}
        <div class="voy-panneau-pied">
          <Bouton compact disabled={!jours.length} onclick={() => (gps = true)}>Ouvrir dans mon GPS</Bouton>
          <Bouton compact variante="contour" onclick={() => (feuille = true)}>Feuille de route</Bouton>
        </div>
      {/if}
    </FeuilleBas>
  </div>
{/if}

{#if gps && voyage}<Modal title="Ouvrir dans mon GPS" onclose={() => (gps = false)}><ExportGps {voyage} /></Modal>{/if}
