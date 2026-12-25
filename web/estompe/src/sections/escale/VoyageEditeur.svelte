<script lang="ts">
  import { Icon, Modal, confirmer, menuFrom, Bouton, BoutonIcone, Attente, EtatVide, Interrupteur, Segments, type MenuItem } from '@plbls/ui-svelte'
  import { tick, untrack } from 'svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { ApiError } from '../../lib/api'
  import { garderPlace } from '../../lib/place.svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { hrefs, router } from '../../lib/route.svelte'
  import { messageOf, notify } from '../../lib/ui'
  import type { Etape, EtapeEntree, Hebergement, Hotel, Jour, Options, Position, ReglesNuit, TypeEtape } from './api'
  import Carte, { type HotelCarte, type Marqueur } from './Carte.svelte'
  import ChoixVoiture from './ChoixVoiture.svelte'
  import CoutsJour from './CoutsJour.svelte'
  import EtapeForm from './EtapeForm.svelte'
  import { heuresDesEtapes, joursDesEtapes, manques, TYPES, typeParDefaut, versEntree } from './etapes'
  import ExportGps from './ExportGps.svelte'
  import { avecCarburant, CARBURANTS, frise, total } from './feuille'
  import { cranSuivant } from './feuillebas'
  import { duree, euros, heure, jourDeDate, km, periode } from './formats'
  import { nommerPoint, type Lieu } from './geocodage'
  import Hebergements from './Hebergements.svelte'
  import NuitRegles from './NuitRegles.svelte'
  import { decoderPolyline6 } from './polyline'
  import RechercheLieu from './RechercheLieu.svelte'
  import { FONDS, type Fond } from './style-ign'
  import VoyageEnvoi from './VoyageEnvoi.svelte'
  import { confirmerSuppression, demanderTitre } from './dialogues'
  import { voyages } from './voyages.svelte'

  let { id }: { id: string } = $props()

  let replie = $state(false)
  let formulaire = $state<{ edition: Etape | null; lieu: Lieu | null; type?: TypeEtape } | null>(null)
  let posePoint = $state<Etape | null>(null)
  let fond = $state<Fond>('plan')
  let modal = $state<'' | 'partage' | 'gps' | 'voiture'>('')
  let cran = $state(1)
  let tirage = $state<number | null>(null)
  let panneau = $state<HTMLElement>()
  let glisse = false
  let vise = ''
  let erreur = $state('')
  let absent = $state(false)
  const saisie = $derived(!!formulaire)
  $effect(() => { if (saisie) return fermableParRetour(() => (formulaire = null)) })
  $effect(() => { if (posePoint) return fermableParRetour(() => (posePoint = null)) })
  $effect(() => { if (formulaire) untrack(() => { if (!cran) cran = 1 }) })
  $effect(() => { if (posePoint) cran = 0 })
  let carte = $state<ReturnType<typeof Carte>>()
  let hautRuban = $state(0)

  $effect(() => {
    const cible = id
    erreur = ''
    absent = false
    formulaire = null
    untrack(() => {
      void lire(cible)
      void voyages.chargerVehicules().catch(() => {})
    })
  })

  async function lire(cible = id) {
    try {
      await voyages.ouvrir(cible)
      if (cible === id) erreur = ''
    } catch (e) {
      if (cible !== id) return
      if (e instanceof ApiError && e.status === 404) absent = true
      else erreur = messageOf(e, 'Voyages ne répond pas. Tes voyages ne sont pas effacés.')
    }
  }

  const v = $derived(voyages.ouvert?.id === id ? voyages.ouvert : null)
  const lecture = $derived(voyages.horsLigne)
  const calcul = $derived(v?.calcul ?? null)
  const perime = $derived(!!v?.calcul_perime)
  const joursCalcul = $derived(calcul?.jours ?? [])
  const joursEtapes = $derived(v ? joursDesEtapes(v.etapes) : [])
  const nbJours = $derived(Math.max(joursEtapes.length, joursCalcul.length, 1))
  const global = $derived(router.parametre('jour') === 'tout')
  const aujourdhui = new Date().toLocaleDateString('sv')
  const choisi = $derived(Number.parseInt(router.parametre('jour'), 10))
  const jour = $derived(Math.max(0, Math.min(choisi ? choisi - 1 : joursCalcul.findIndex((x) => x.date === aujourdhui), nbJours - 1)))
  const voirJour = (i: number) => router.regler({ jour: i + 1 })
  const hrefFeuille = $derived(hrefs.voyages('v', id, 'feuille', global ? '' : `jour=${jour + 1}`))
  const j = $derived<Jour | undefined>(joursCalcul[jour])
  const etapesDuJour = $derived(joursEtapes[jour] ?? [])
  const heures = $derived(heuresDesEtapes(joursCalcul))
  const manquants = $derived(v ? manques(v.etapes.map(versEntree)) : [])
  const enCalcul = $derived(voyages.calcul === 'en_cours')
  const nuitDuJour = $derived(etapesDuJour.length > 1 ? etapesDuJour.findLast((e) => e.type === 'nuit') : undefined)
  const nuitCalc = $derived(j?.nuit ?? null)
  const nuitLibre = $derived(!!nuitDuJour && !nuitDuJour.fixee && !!nuitCalc && !perime)
  const listeHotels = $derived(nuitLibre ? (voyages.hebergements?.liste ?? []) : [])

  $effect(() => {
    const n = nuitCalc
    if (!nuitLibre || !n) return
    untrack(() => void voyages.chercherHebergements({ lat: n.lat, lon: n.lon }, n.rayon_km))
  })

  const villeNuit = (eid: string) => joursCalcul.find((x) => x.nuit?.etape_id === eid)?.arrivee.nom ?? ''
  const resume = $derived.by(() => {
    const t = global ? calcul?.totaux : j
    if (!t || enCalcul) return ''
    const complet = global ? joursCalcul.every(avecCarburant) : !!j && avecCarburant(j)
    return `${km(t.distance_m)} · ${duree(t.duree_conduite_s)} de route · ${total(t.total_cents, false, complet)}`
  })

  const tracesCarte = $derived(joursCalcul.map((x) => ({ geometrie: x.geometrie, actif: global || x.index === jour })))
  const marqueurs = $derived.by<Marqueur[]>(() => {
    if (!v) return []
    const m: Marqueur[] = []
    for (const e of v.etapes) if (e.lat != null && e.lon != null) m.push({ id: e.id, lat: e.lat, lon: e.lon, genre: e.type, nom: e.hebergement?.nom || e.nom || TYPES[e.type] })
    for (const x of joursCalcul) if (x.nuit && !x.nuit.fixee) m.push({ id: x.nuit.etape_id, lat: x.nuit.lat, lon: x.nuit.lon, genre: 'nuit', nom: x.arrivee.nom ? `vers ${x.arrivee.nom}` : 'à placer' })
    if (j && !global) {
      for (const p of j.pauses) m.push({ id: `pause-${p.debut}`, lat: p.lat, lon: p.lon, genre: 'pause', nom: heure(p.debut) })
      for (const p of j.pleins) m.push({ id: `plein-${p.km}`, lat: p.lat, lon: p.lon, genre: 'plein', nom: `km ${Math.round(p.km)}` })
    }
    const l = formulaire?.lieu
    if (l) m.push({ id: 'pose', lat: l.lat, lon: l.lon, genre: 'pose', nom: l.nom })
    return m
  })
  const hotelsCarte = $derived<HotelCarte[]>(listeHotels.map((h, i) => ({ id: h.id, lat: h.lat, lon: h.lon, nom: h.nom, numero: i + 1 })))
  const cercle = $derived(nuitLibre && nuitCalc ? { lat: nuitCalc.lat, lon: nuitCalc.lon, rayon_km: nuitDuJour?.nuit.rayon_km ?? nuitCalc.rayon_km } : null)

  const pointsDuJour = $derived.by<Position[]>(() => {
    if (global) {
      const tous = joursCalcul.flatMap((x) => decoderPolyline6(x.geometrie))
      return tous.length ? tous : (v?.etapes ?? []).filter((e) => e.lat != null && e.lon != null).map((e) => ({ lat: e.lat!, lon: e.lon! }))
    }
    if (j) return decoderPolyline6(j.geometrie)
    return etapesDuJour.filter((e) => e.lat != null && e.lon != null).map((e) => ({ lat: e.lat!, lon: e.lon! }))
  })
  let cadre = ''
  $effect(() => {
    const cle = `${id}:${global ? 'tout' : jour}:${calcul?.calcule_at ?? ''}:${pointsDuJour.length}`
    if (!carte || !pointsDuJour.length || cle === cadre) return
    cadre = cle
    carte.cadrer(pointsDuJour)
  })

  async function viser(selecteur: string) {
    if (typeof matchMedia !== 'function' || !matchMedia('(pointer: fine)').matches) return
    await tick()
    panneau?.querySelector<HTMLElement>(selecteur)?.focus()
  }
  $effect(() => {
    if (!v || lecture || vise === v.id) return
    vise = v.id
    if (untrack(() => manquants.length)) void viser('.voy-recherche input')
  })
  const ouvrirEtape = (e: Etape) => { formulaire = { edition: e, lieu: null }; void viser('.voy-form input, .voy-form select') }
  const nouvelleAvec = (lieu: Lieu) => { formulaire = { edition: null, lieu }; void viser('button[type="submit"]') }

  const hauteurs = () => { const h = panneau?.parentElement?.clientHeight ?? 0; return [168, Math.round(h * 0.54), h - 8] }
  function saisir(ev: PointerEvent) {
    const poignee = ev.currentTarget as HTMLElement
    const depart = ev.clientY
    const hauteur = panneau?.offsetHeight ?? 0
    const fin = new AbortController()
    glisse = false
    poignee.setPointerCapture?.(ev.pointerId)
    poignee.addEventListener('pointermove', (e) => {
      if (Math.abs(e.clientY - depart) > 6) glisse = true
      if (glisse) tirage = Math.max(120, Math.min(hauteurs()[2], hauteur + depart - e.clientY))
    }, { signal: fin.signal })
    const lacher = () => {
      fin.abort()
      if (tirage !== null) cran = cranSuivant(hauteurs(), cran, tirage)
      tirage = null
    }
    poignee.addEventListener('pointerup', lacher, { signal: fin.signal })
    poignee.addEventListener('pointercancel', lacher, { signal: fin.signal })
  }
  const toucher = () => { if (!glisse) cran = (cran + 1) % 3; glisse = false }
  const recadrer = (e: TransitionEvent) => { if (e.target === panneau && e.propertyName === 'height' && cran < 2 && pointsDuJour.length) carte?.cadrer(pointsDuJour) }

  const ecrire = async (faire: () => Promise<unknown>, echec: string) => {
    try { await faire() } catch (e) { notify.error(e, echec) }
  }

  const remplacer = (etapes: EtapeEntree[]) => ecrire(async () => {
    const nuit = etapes.filter((e) => e.type === 'nuit').length > (v?.etapes.filter((e) => e.type === 'nuit').length ?? 0)
    await voyages.remplacerEtapes(etapes)
    formulaire = null
    void viser('.voy-recherche input')
    if (!nuit) return
    await tick()
    panneau?.querySelector('.voy-nuit')?.scrollIntoView?.({ block: 'start' })
  }, 'Les étapes n’ont pas pu être enregistrées')
  const patchEtape = (eid: string, p: Parameters<typeof voyages.modifierEtape>[1]) => ecrire(() => voyages.modifierEtape(eid, p), 'L’étape n’a pas pu être modifiée')

  async function renommer() {
    if (!v) return
    const titre = await demanderTitre(v.titre)
    if (titre) await ecrire(() => voyages.modifier({ titre }), 'Le voyage n’a pas pu être renommé')
  }

  async function supprimer() {
    if (!v || !(await confirmerSuppression(v.titre))) return
    await ecrire(async () => { await voyages.supprimer(v.id); router.remonter(hrefs.voyages()) }, 'Le voyage n’a pas pu être supprimé')
  }

  async function supprimerEtape(e: Etape) {
    if (!v || !(await confirmer({ titre: `Supprimer « ${e.nom || TYPES[e.type]} » ?`, message: e.type === 'nuit' ? 'La nuit, son hôtel et son prix seront effacés.' : 'L’étape sera effacée et la route recalculée.', action: 'Supprimer', destructif: true }))) return
    await remplacer(v.etapes.filter((x) => x.id !== e.id).map(versEntree))
  }

  async function poser(p: Position) {
    if (!formulaire) formulaire = { edition: null, lieu: null }
    const lieu: Lieu = { ...p, nom: '', detail: '', ville: '' }
    formulaire = { ...formulaire, lieu }
    void viser('button[type="submit"]')
    const nom = await nommerPoint(p)
    if (formulaire?.lieu === lieu) formulaire = { ...formulaire, lieu: { ...lieu, nom: nom || 'Point sur la carte', ville: nom } }
  }

  async function clic(p: Position) {
    if (lecture) return
    if (posePoint) {
      const n = posePoint
      posePoint = null
      cran = 1
      await patchEtape(n.id, { nuit: { ...n.nuit, point: p } })
      return
    }
    if (formulaire || (v && !v.etapes.length)) await poser(p)
  }
  const menuCarte = (p: Position): MenuItem[] => (!v || lecture || posePoint ? [] : [{ label: 'Ajouter une étape ici', icone: 'plus', run: () => void poser(p) }])

  async function choisirVoiture(vid: string) {
    modal = ''
    await ecrire(() => voyages.modifier({ vehicule_id: vid }), 'Le véhicule n’a pas pu être changé')
  }

  const menuFonds = (el: HTMLElement) => menuFrom(el, FONDS.map((f) => ({ label: f.label, checked: fond === f.id, run: () => (fond = f.id) })))

  const choisirHotel = (n: Etape, h: Hebergement) => patchEtape(n.id, { hebergement_id: h.id })
  const majHotel = (n: Etape, h: Hotel) => patchEtape(n.id, { hotel: h })
  const majNuit = (n: Etape, r: ReglesNuit) => patchEtape(n.id, { nuit: r })
  const debutJour = $derived(etapesDuJour[0])
  const majOptions = (o: Options) => { if (debutJour) void patchEtape(debutJour.id, { options: o }) }

  const sousTitre = (e: Etape, debut: boolean): string => {
    if (debut && e.type === 'nuit') return `Départ du jour · reprise ${e.nuit.reprise}`
    if (e.type === 'arret') return `Arrêt · ${duree((e.duree_min ?? 0) * 60)}`
    if (e.type === 'depart') return e.depart_at ? `Départ · ${jourDeDate(e.depart_at.slice(0, 10))}` : 'Départ · date à fixer'
    return TYPES[e.type]
  }
  const heureDe = (e: Etape, debut: boolean) => {
    if (enCalcul) return ''
    if (debut && e.type === 'nuit') return j ? heure(j.depart.heure) : e.nuit.reprise
    const h = heures.get(e.id)
    return h ? heure(h.heure) : ''
  }

  const fr = $derived(j ? frise(j) : null)
  const avecRuban = $derived(!!v && (global ? !!calcul : !!j))
  const vehicule = $derived(v?.vehicule ?? null)
  const entete = $derived([joursCalcul.length ? periode(joursCalcul[0].depart.heure, joursCalcul.at(-1)!.arrivee.heure) : '', vehicule ? `${vehicule.nom} ${CARBURANTS[vehicule.carburant].toLowerCase()}` : ''].filter(Boolean).join(' · '))
  const contexteForm = $derived(j ? `${jourDeDate(j.date)}${formulaire?.edition ? '' : ` · après ${etapesDuJour.filter((e) => e.type !== 'nuit' || e === etapesDuJour[0]).at(-1)?.nom || 'le départ'}`}` : '')


  const retour = { label: 'Mes voyages', href: hrefs.voyages() }
  completerEntete(() => (v ? { titre: v.titre, retour, detail: entete || undefined, outils: lecture ? undefined : outils } : { retour }))
</script>

{#snippet outils()}<BoutonIcone icone="crayon" label="Renommer le voyage" onclick={renommer} />{/snippet}

{#if absent}
  <div class="voy-page"><div class="voy-page-col"><EtatVide icone="voiture" titre="Ce voyage n’existe plus" texte="Il a été supprimé, ou il n’est pas à toi.">{#snippet action()}<a class="plbls-button" href={hrefs.voyages()}>Mes voyages</a>{/snippet}</EtatVide></div></div>
{:else if erreur && !v}
  <div class="voy-page"><div class="voy-page-col"><Attente titre="Ce voyage ne s’ouvre pas" {erreur} reessayer={() => lire()} /></div></div>
{:else}
  <div class="voy-editeur" class:voy-editeur--replie={replie} style:--voy-bas={avecRuban ? `${hautRuban + 32}px` : undefined}>
    <Carte bind:this={carte} traces={tracesCarte} {marqueurs} hotels={hotelsCarte} hotelChoisi={nuitDuJour?.hebergement?.id ?? ''} {cercle} {fond} pose={!!formulaire || !!posePoint} onclic={clic} onhotel={(hid) => { const h = listeHotels.find((x) => x.id === hid); if (h && nuitDuJour && !lecture) void choisirHotel(nuitDuJour, h) }} onmarqueur={(eid) => { const e = v?.etapes.find((x) => x.id === eid); if (e && !lecture) { replie = false; ouvrirEtape(e) } }} menu={menuCarte} label="Carte du voyage {v?.titre ?? ''}" />

    {#if !v}
      <div class="voy-panneau voy-surface" aria-busy="true"><Attente texte="Lecture du voyage…" reessayer={() => lire()} /></div>
    {:else if replie}
      <button type="button" class="voy-pilule voy-surface" onclick={() => (replie = false)} aria-expanded="false">{v.titre} <span class="voy-lab">{v.etapes.length} étape{v.etapes.length > 1 ? 's' : ''}</span></button>
    {:else}
      <section class="voy-panneau voy-surface" aria-label="Étapes du voyage" bind:this={panneau} data-cran={cran} style:height={tirage === null ? undefined : `${tirage}px`} style:transition={tirage === null ? undefined : 'none'} ontransitionend={recadrer} use:garderPlace>
        <button type="button" class="voy-poignee" aria-label="Agrandir ou réduire la feuille" onpointerdown={saisir} onclick={toucher}></button>
        {#if formulaire}
          <EtapeForm etapes={v.etapes} edition={formulaire.edition} typeInitial={formulaire.type ?? null} {jour} trajet={j ?? null} lieu={formulaire.lieu} contexte={contexteForm} enCours={voyages.enCours} onlieu={(l) => { if (formulaire) formulaire = { ...formulaire, lieu: l }; if (l) void viser('button[type="submit"]') }} onannuler={() => (formulaire = null)} onvalider={remplacer} onsupprimer={formulaire.edition ? () => void supprimerEtape(formulaire!.edition!) : undefined} />
        {:else}
          <div class="voy-panneau-tete">
            <h2 class="voy-titre grow">Étapes</h2>
            <button type="button" class="voy-icone" aria-label="Réduire" title="Réduire" aria-expanded="true" onclick={() => (replie = true)}><Icon name="bas" size={18} /></button>
          </div>
          {#if resume}<p class="voy-resume voy-mobile-seul">{resume}</p>{/if}
          {#if enCalcul}<div class="voy-calcul"><Attente texte="Calcul de l’itinéraire…" reessayer={() => voyages.calculer()} /></div>{/if}

          {#if lecture}<p class="voy-alerte" role="status">Hors ligne : lecture seule. <a href={hrefFeuille}>Feuille de route</a></p>{/if}

          {#if nbJours > 1}
            <Segments mode="onglets" apparence="puces" label="Jours" valeur={global ? 'tout' : String(jour)} onchange={(c) => (c === 'tout' ? router.regler({ jour: 'tout' }) : voirJour(Number(c)))} options={[
              ...(joursCalcul.length > 1 ? [{ valeur: 'tout', label: 'Tout le voyage' }] : []),
              ...Array.from({ length: nbJours }, (_, i) => ({ valeur: String(i), label: joursCalcul[i] ? jourDeDate(joursCalcul[i].date) : `Jour ${i + 1}` })),
            ]} />
          {/if}

          {#if !enCalcul}
          {#if voyages.erreurCalcul}<p class="voy-alerte" role="alert">{voyages.erreurCalcul} <Bouton variante="lien" onclick={() => void voyages.calculer()}>Réessayer</Bouton></p>
          {:else if manquants.length}<ul class="voy-manques">{#each manquants as m (m)}<li>{m}</li>{/each}</ul>
          {:else if perime && !lecture}<p class="voy-alerte">Itinéraire à recalculer. <Bouton variante="lien" onclick={() => void voyages.calculer()}>Recalculer</Bouton></p>{/if}
          {/if}

          {#if global}
            <ol class="voy-jours-liste">
              {#each joursCalcul as x (x.index)}
                <li>
                  <button type="button" class="voy-etape" onclick={() => voirJour(x.index)}>
                    <span class="voy-etape-texte"><span class="voy-etape-nom">{x.depart.nom || 'Départ'} → {x.nuit ? (x.nuit.hebergement?.nom || (x.arrivee.nom ? `nuit vers ${x.arrivee.nom}` : 'nuit à placer')) : x.arrivee.nom}</span><span class="voy-lab">{jourDeDate(x.date)} · {km(x.distance_m)} · {duree(x.duree_conduite_s)} de route{avecCarburant(x) ? '' : ' · hors carburant'}</span></span>
                    <span class="voy-heure">{euros(x.total_cents)}</span>
                  </button>
                </li>
              {/each}
            </ol>
            {#if calcul}<p class="voy-lab voy-mobile-seul">Carburant {joursCalcul.every(avecCarburant) ? euros(calcul.totaux.carburant_cents) : 'prix inconnu'} · péages {euros(calcul.totaux.peage_cents)} · hébergements {euros(calcul.totaux.hotel_cents)}</p>{/if}
          {:else}
          <ol class="voy-etapes">
            {#each etapesDuJour as e, i (e.id + i)}
              {@const debut = i === 0}
              {#if e.type === 'nuit' && !debut}
                <li class="voy-nuit">
                  <button type="button" class="voy-etape voy-etape--nuit" disabled={lecture} onclick={() => ouvrirEtape(e)}>
                    <span class="voy-etape-ico voy-rose" aria-hidden="true"><Icon name="lune" size={20} /></span>
                    <span class="voy-etape-nom">{e.fixee ? `Nuit · ${e.hebergement?.nom || e.nom || 'lieu choisi'}` : villeNuit(e.id) ? `Dormir vers ${villeNuit(e.id)}` : 'Où dormir ?'}</span>
                    <span class="voy-heure voy-rose">{heureDe(e, false)}</span>
                  </button>
                  <div class="voy-creux">
                    <Hebergements liste={listeHotels} choisi={e.hebergement} fixee={e.fixee} hotel={e.hotel} chargement={nuitLibre && !!voyages.hebergements && !voyages.hebergements.liste.length && !voyages.hebergements.erreur && voyages.hebergements.maj_at === null} erreur={nuitLibre ? (voyages.hebergements?.erreur ?? '') : perime || !nuitCalc ? 'Les hébergements apparaissent une fois l’itinéraire calculé.' : ''} desactive={lecture || voyages.enCours} reessayer={nuitLibre && nuitCalc ? () => voyages.chercherHebergements({ lat: nuitCalc.lat, lon: nuitCalc.lon }, nuitCalc.rayon_km) : undefined} onchoisir={(h) => void choisirHotel(e, h)} onhotel={(h) => void majHotel(e, h)} onliberer={() => void patchEtape(e.id, { hebergement_id: null })} />
                    {#if !e.fixee}
                      <details class="voy-details" open={posePoint?.id === e.id}>
                        <summary>Changer où je m’arrête<Icon name="bas" size={16} /></summary>
                        <NuitRegles etape={e} calcul={nuitCalc} {perime} pose={posePoint?.id === e.id} desactive={lecture || voyages.enCours} onchanger={(r) => void majNuit(e, r)} onpoint={() => (posePoint = e)} />
                      </details>
                    {/if}
                  </div>
                </li>
              {:else}
                <li>
                  <button type="button" class="voy-etape" disabled={lecture} onclick={() => ouvrirEtape(e)}>
                    <span class="voy-etape-pastille voy-etape-pastille--{debut && e.type === 'nuit' ? 'depart' : e.type}" aria-hidden="true"></span>
                    <span class="voy-etape-texte"><span class="voy-etape-nom">{(debut && e.type === 'nuit' ? e.hebergement?.nom || e.nom || joursCalcul[jour]?.depart.nom : e.nom) || TYPES[e.type]}</span><span class="voy-lab">{sousTitre(e, debut)}</span></span>
                    <span class="voy-heure">{heureDe(e, debut)}</span>
                  </button>
                </li>
              {/if}
            {/each}
          </ol>
          {/if}

          {#if !lecture && !global}
            <RechercheLieu onchoix={nouvelleAvec} note={!v.etapes.length ? 'Commence par le départ : cherche un lieu ou touche la carte.' : typeParDefaut(v.etapes) === 'destination' ? 'Ajoute maintenant l’arrivée.' : ''} />
            {#if v.etapes.length}<Bouton variante="contour" compact onclick={() => (formulaire = { edition: null, lieu: null, type: 'nuit' })}><Icon name="lune" size={16} />Ajouter une nuit</Bouton>{/if}
          {/if}

          {#if debutJour && !lecture && !global}
            <details class="voy-details">
              <summary>Options de route du jour<Icon name="bas" size={16} /></summary>
              <Interrupteur checked={debutJour.options.eviter_peages} onchange={(oui) => majOptions({ ...debutJour.options, eviter_peages: oui })}>Éviter les péages</Interrupteur>
              <Interrupteur checked={debutJour.options.eviter_autoroutes} onchange={(oui) => majOptions({ ...debutJour.options, eviter_autoroutes: oui })}>Éviter les autoroutes</Interrupteur>
              <Interrupteur checked={debutJour.options.eviter_ferries} onchange={(oui) => majOptions({ ...debutJour.options, eviter_ferries: oui })}>Éviter les ferries</Interrupteur>
              <p class="voy-lab">Autoroutes et ferries : une préférence de l’itinéraire, pas une garantie.</p>
            </details>
            <details class="voy-details">
              <summary>Réglages du voyage<Icon name="bas" size={16} /></summary>
              <label class="voy-champ">Véhicule
                <select class="plbls-input" value={v.vehicule_id ?? ''} onchange={(ev) => void ecrire(() => voyages.modifier({ vehicule_id: ev.currentTarget.value || null }), 'Le véhicule n’a pas pu être changé')}>
                  <option value="">Aucun</option>
                  {#each voyages.vehicules as x (x.id)}<option value={x.id}>{x.nom}</option>{/each}
                </select>
              </label>
              <a class="voy-lab" href={hrefs.voyages('vehicules')}>Gérer mes véhicules</a>
              <Interrupteur checked={v.pauses.actives} onchange={(actives) => void ecrire(() => voyages.modifier({ pauses: { ...v.pauses, actives } }), 'Les pauses n’ont pas pu être changées')}>Pauses automatiques</Interrupteur>
              {#if v.pauses.actives}
                <div class="voy-regles-reglages">
                  <label class="voy-mini">Toutes les (min)<input type="number" min="30" max="480" step="10" value={v.pauses.toutes_min} onchange={(ev) => { const n = Math.round(Number(ev.currentTarget.value)); if (n >= 30 && n <= 480) void ecrire(() => voyages.modifier({ pauses: { ...v.pauses, toutes_min: n } }), 'Les pauses n’ont pas pu être changées') }} /></label>
                  <label class="voy-mini">Durée (min)<input type="number" min="5" max="120" step="5" value={v.pauses.duree_min} onchange={(ev) => { const n = Math.round(Number(ev.currentTarget.value)); if (n >= 5 && n <= 120) void ecrire(() => voyages.modifier({ pauses: { ...v.pauses, duree_min: n } }), 'Les pauses n’ont pas pu être changées') }} /></label>
                </div>
              {/if}
              <Bouton variante="discret" danger compact onclick={supprimer}>Supprimer le voyage</Bouton>
            </details>
          {/if}

          {#if j && !global && !enCalcul}
            <div class="voy-mobile-seul"><CoutsJour onvehicule={() => (modal = 'voiture')} jour={j} carburant={calcul?.vehicule?.carburant ?? null} prixManuel={v.prix_litre_manuel_mil} editable={!lecture} onpeage={(c) => debutJour && void patchEtape(debutJour.id, { peage_manuel_cents: c })} onprix={(m) => void ecrire(() => voyages.modifier({ prix_litre_manuel_mil: m }), 'Le prix n’a pas pu être enregistré')} /></div>
          {/if}

          <div class="voy-panneau-pied">
            <Bouton variante={calcul ? 'plein' : 'contour'} compact disabled={!calcul} onclick={() => (modal = 'gps')}>Ouvrir dans mon GPS</Bouton>
            <a class="plbls-button plbls-button--contour plbls-button--compact" href={hrefFeuille}>Feuille de route</a>
          </div>
        {/if}
      </section>
    {/if}

    <div class="voy-outils">
      <div class="voy-fonds voy-surface"><Segments label="Fond de carte" options={FONDS.map((f) => ({ valeur: f.id, label: f.label }))} bind:valeur={fond} /></div>
      <Bouton variante="contour" class="voy-ombre voy-fond-court" aria-haspopup="menu" onclick={(e) => menuFonds(e.currentTarget as HTMLElement)}>Fond</Bouton>
      <Bouton variante="contour" class="voy-ombre" disabled={!v || lecture} onclick={() => (modal = 'partage')}><Icon name="envoie" size={16} />Partager</Bouton>
    </div>
    <div class="voy-zoom voy-surface">
      <button type="button" aria-label="Zoomer" title="Zoomer" onclick={() => carte?.zoomer(1)}><Icon name="plus" size={18} /></button>
      <button type="button" aria-label="Dézoomer" title="Dézoomer" onclick={() => carte?.zoomer(-1)}><Icon name="minus" size={18} /></button>
    </div>

    {#if v && global && calcul && !enCalcul}
      <div class="voy-ruban voy-surface" bind:offsetHeight={hautRuban}>
        <div class="voy-frise">
          <div class="voy-frise-tete"><span>{joursCalcul[0] ? `${heure(joursCalcul[0].depart.heure)} ${joursCalcul[0].depart.nom}` : ''}</span><span>{joursCalcul.length} jour{joursCalcul.length > 1 ? 's' : ''} · {km(calcul.totaux.distance_m)} · {duree(calcul.totaux.duree_conduite_s)} de route</span><span>{joursCalcul.at(-1) ? `${heure(joursCalcul.at(-1)!.arrivee.heure)} ${joursCalcul.at(-1)!.arrivee.nom}` : ''}</span></div>
          <p class="voy-lab">Carburant {joursCalcul.every(avecCarburant) ? euros(calcul.totaux.carburant_cents) : 'prix inconnu'} · péages {euros(calcul.totaux.peage_cents)} · hébergements {euros(calcul.totaux.hotel_cents)}</p>
        </div>
        <div class="voy-cout-total"><span class="voy-lab">Tout le voyage</span><span class="voy-total">{euros(calcul.totaux.total_cents)}</span>{#if !joursCalcul.every(avecCarburant)}<span class="voy-lab">hors carburant</span>{/if}</div>
      </div>
    {:else if v && j && fr && !enCalcul}
      <div class="voy-ruban voy-surface" bind:offsetHeight={hautRuban}>
        <div class="voy-frise">
          <div class="voy-frise-tete"><span>{heure(j.depart.heure)} {j.depart.nom}</span><span>{jourDeDate(j.date)} · {km(j.distance_m)} · {duree(j.duree_conduite_s)} de route · {j.pauses.length} pause{j.pauses.length > 1 ? 's' : ''}</span><span>{heure(j.arrivee.heure)} {j.nuit ? (j.arrivee.nom ? `nuit vers ${j.arrivee.nom}` : 'nuit') : j.arrivee.nom}</span></div>
          <div class="voy-frise-barre" aria-hidden="true">{#each fr.segments as s, i (i)}<span class="voy-frise-seg voy-frise-seg--{s.genre}" style:flex={s.poids}></span>{/each}</div>
          {#if fr.reperes.length}<div class="voy-frise-reperes">{#each fr.reperes as r (r)}<span>{r}</span>{/each}</div>{/if}
        </div>
        <CoutsJour onvehicule={() => (modal = 'voiture')} jour={j} carburant={calcul?.vehicule?.carburant ?? null} prixManuel={v.prix_litre_manuel_mil} editable={!lecture} onpeage={(c) => debutJour && void patchEtape(debutJour.id, { peage_manuel_cents: c })} onprix={(m) => void ecrire(() => voyages.modifier({ prix_litre_manuel_mil: m }), 'Le prix n’a pas pu être enregistré')} />
      </div>
    {/if}
  </div>

  {#if modal === 'partage' && v}<Modal title="Partager dans un message" wide onclose={() => (modal = '')}><VoyageEnvoi voyage={v} /></Modal>{/if}
  {#if modal === 'voiture' && v}<Modal title="Choisir ma voiture" onclose={() => (modal = '')}><ChoixVoiture onchoix={choisirVoiture} /></Modal>{/if}
  {#if modal === 'gps' && v}<Modal title="Ouvrir dans mon GPS" onclose={() => (modal = '')}><ExportGps voyage={v} {jour} /></Modal>{/if}
{/if}
