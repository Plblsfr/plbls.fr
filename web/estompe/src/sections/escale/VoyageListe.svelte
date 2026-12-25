<script lang="ts">
  import { Attente, Icon, Bouton, BoutonIcone, Etiquette, Modal, Segments, ctx, menuFrom, type MenuItem } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import { completerEntete } from '../../lib/entete.svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../lib/ui'
  import { voyagesApi, type Voyage, type VoyageResume } from './api'
  import Apercu from './Apercu.svelte'
  import VoyageEnvoi from './VoyageEnvoi.svelte'
  import { confirmerSuppression, demanderTitre } from './dialogues'
  import { pointsApercu } from './feuille'
  import { duree, km, periode } from './formats'
  import { decoderPolyline6 } from './polyline'
  import { fin, ordonner, passe } from './ordre'
  import { voyages } from './voyages.svelte'

  const filtre = $derived(['passes', 'recus'].includes(router.parametre('filtre')) ? router.parametre('filtre') : 'avenir')
  const telephone = new MediaQuery('max-width: 720px')
  const cadre = $derived(telephone.current ? { largeur: 270, hauteur: 270, entier: true } : {})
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

  const cherche = $derived(recherche.trim().toLowerCase())
  const dates = (v: VoyageResume) => (v.depart_at ? periode(v.depart_at, new Date(fin(v) ?? Date.parse(v.depart_at)).toISOString()) : 'Date à fixer')
  const trouve = (...textes: string[]) => textes.join(' ').toLowerCase().includes(cherche)
  const trouves = $derived(voyages.liste.filter((v) => trouve(v.titre, dates(v))))
  const avenir = $derived(ordonner(trouves.filter((v) => !passe(v)), 'avenir'))
  const passes = $derived(ordonner(trouves.filter(passe), 'passes'))
  const affiches = $derived(filtre === 'passes' ? passes : filtre === 'avenir' ? avenir : [])
  const recus = $derived(voyages.gardes.flatMap((g) => {
    if (!g.partage || !g.message) return []
    const v = voyages.apercus[g.id]
    const jours = v?.calcul?.jours ?? []
    const quand = periode(jours[0]?.depart.heure ?? null, jours.at(-1)?.arrivee.heure ?? null)
    const de = g.de ? app.nomDuCompte(g.de.id, g.de.pseudo) : ''
    return trouve(g.titre, quand, de) ? [{ ...g, v, quand, de }] : []
  }))
  const bouts = (trace: string) => { const p = decoderPolyline6(trace); return p.length ? [{ ...p[0], genre: 'depart' as const }, { ...p.at(-1)!, genre: 'arrivee' as const }] : [] }
  const chiffres = (jours: number, distance: number, temps: number) => `${km(distance)} · ${jours} jour${jours > 1 ? 's' : ''} · ${duree(temps)}`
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

{#snippet action()}<Bouton disabled={creation} onclick={nouveau}><Icon name="plus" size={16} />Préparer un voyage</Bouton>{/snippet}

<div class="voy-page" use:garderPlace>
  <div class="voy-page-col voy-page-col--large">
    <Segments class="voy-filtres" label="Filtrer les voyages" valeur={filtre} onchange={(f) => router.regler({ filtre: f === 'avenir' ? '' : f })} options={[
      { valeur: 'avenir', label: 'À venir', compte: voyages.listeChargee ? avenir.length : '' },
      { valeur: 'passes', label: 'Passés', compte: voyages.listeChargee ? passes.length : '' },
      { valeur: 'recus', label: 'Reçus', compte: recus.length },
    ]} />
    {#if filtre === 'recus'}
      {#if recus.length}
        <div class="voy-grille">
          {#each recus as r (r.id)}
            <a class="voy-tuile" href={hrefs.voyages('partage', r.id, undefined, `m=${encodeURIComponent(r.message!)}`)}>
              <div class="voy-tuile-apercu">
                {#if r.v?.calcul}<Apercu trace={r.v.calcul.apercu} points={pointsApercu(r.v)} {...cadre} label="Aperçu de l’itinéraire {r.titre}" />{:else}<span class="voy-tuile-vide" aria-hidden="true"><Icon name="voiture" size={40} /></span>{/if}
              </div>
              <div class="voy-tuile-corps">
                <p class="voy-lab">{r.quand}</p>
                <p class="voy-tuile-titre">{r.titre}</p>
                {#if r.de}<p class="voy-lab">Envoyé par {r.de}</p>{/if}
              </div>
            </a>
          {/each}
        </div>
      {:else}
        <p class="v-note">{cherche ? 'Aucun voyage reçu ne porte ce nom.' : 'Les voyages qu’on t’envoie dans un message apparaissent ici dès que tu les as ouverts sur cet appareil.'}</p>
      {/if}
    {:else}
    {#if erreur || !voyages.listeChargee}
      <Attente {erreur} reessayer={lire} texte="Lecture de tes voyages…" />
      {#if erreur && voyages.gardes.length}
        <ul class="voy-gardes">{#each voyages.gardes as g (g.id)}<li><a class="voy-garde" href={g.partage ? hrefs.voyages('partage', g.id, undefined, `m=${encodeURIComponent(g.message ?? '')}`) : hrefs.voyages('v', g.id, 'feuille')}><Icon name="voiture" size={18} />{g.titre}</a></li>{/each}</ul>
      {/if}
    {/if}
    {#if voyages.listeChargee}
    <div class="voy-grille">
      {#each affiches as v (v.id)}
        {@const g = voyages.apercus[v.id]}
        <div class="voy-tuile-cadre">
        <a class="voy-tuile" href={hrefs.voyages('v', v.id)} use:ctx={() => menu(v)}>
          <div class="voy-tuile-apercu">
            {#if v.resume?.apercu}<Apercu trace={v.resume.apercu} points={g?.calcul?.apercu === v.resume.apercu ? pointsApercu(g) : bouts(v.resume.apercu)} {...cadre} label="Aperçu de l’itinéraire {v.titre}" />{:else if g?.calcul}<Apercu trace={g.calcul.apercu} points={pointsApercu(g)} {...cadre} label="Aperçu de l’itinéraire {v.titre}" />{:else}<span class="voy-tuile-vide" aria-hidden="true"><Icon name="voiture" size={40} /></span>{/if}
          </div>
          <div class="voy-tuile-corps">
            <p class="voy-lab">{dates(v)}</p>
            <p class="voy-tuile-titre">{v.titre}</p>
            <p class="voy-tuile-pied">
              <span>{v.resume ? chiffres(v.resume.jours, v.resume.distance_m, v.resume.duree_conduite_s) : 'Itinéraire à calculer'}</span>
              <Etiquette>{etat(v)}</Etiquette>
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
    {/if}
  </div>
</div>
{#if aPartager}<Modal title="Partager dans un message" wide onclose={() => (aPartager = null)}><VoyageEnvoi voyage={aPartager} /></Modal>{/if}
