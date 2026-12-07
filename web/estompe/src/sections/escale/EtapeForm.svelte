<script lang="ts">
  import { untrack } from 'svelte'
  import ChampDate from '../../components/ChampDate.svelte'
  import Icon from '../../components/Icon.svelte'
  import type { Etape, EtapeEntree, TypeEtape } from './api'
  import { insertion, NUIT_DEFAUT, nouvelleEtape, TYPES, typeParDefaut, typesPossibles, versEntree } from './etapes'
  import { enFrance } from './geo'
  import { local, vers } from './formats'
  import type { Lieu } from './geocodage'
  import RechercheLieu from './RechercheLieu.svelte'

  let { etapes, edition = null, typeInitial = null, jour = 0, lieu = null, contexte = '', enCours = false, onlieu, onannuler, onvalider, onsupprimer }: {
    etapes: Etape[]
    edition?: Etape | null
    typeInitial?: TypeEtape | null
    jour?: number
    lieu?: Lieu | null
    contexte?: string
    enCours?: boolean
    onlieu: (l: Lieu | null) => void
    onannuler: () => void
    onvalider: (etapes: EtapeEntree[]) => void
    onsupprimer?: () => void
  } = $props()

  const DUREES = [10, 20, 30, 45, 60, 90, 120, 180, 240]

  let type = $state<TypeEtape>('arret')
  let nom = $state('')
  let depart = $state('')
  let dureeMin = $state(20)
  let arrivee = $state('')
  let erreur = $state('')

  $effect(() => {
    const e = edition
    type = e?.type ?? (typeInitial && typesPossibles(etapes).includes(typeInitial) ? typeInitial : typeParDefaut(etapes))
    nom = e?.nom ?? ''
    depart = local(e?.depart_at) || ''
    dureeMin = e?.duree_min ?? 20
    arrivee = e ? (e.nuit.heure_limite ?? '') : (NUIT_DEFAUT.heure_limite ?? '')
    erreur = ''
  })
  $effect(() => { const l = lieu; if (l) untrack(() => { if (!nom || !edition) nom = l.nom }) })

  const types = $derived(typesPossibles(etapes, edition?.type))
  const position = $derived(lieu ?? (edition && edition.lat != null && edition.lon != null ? { lat: edition.lat, lon: edition.lon, nom: edition.nom } : null))

  function valider(e: SubmitEvent) {
    e.preventDefault()
    erreur = ''
    if (type !== 'nuit' && !position) return void (erreur = 'Choisissez un lieu ou touchez la carte.')
    if (position && !enFrance(position)) return void (erreur = 'Ce lieu est hors de France.')
    if (type === 'depart' && !vers(depart)) return void (erreur = 'Indiquez la date et l’heure du départ.')
    if (nom.length > 120) return void (erreur = '120 caractères au plus.')
    const nuitLibre = type === 'nuit' && !position
    const regles = edition?.nuit ?? NUIT_DEFAUT
    if (nuitLibre && !arrivee && !regles.conduite_max_min && !regles.distance_max_km && !regles.point) return void (erreur = 'Indiquez l’heure d’arrivée à l’hôtel.')
    const base = edition ? versEntree(edition) : nouvelleEtape(type, null)
    const etape: EtapeEntree = versEntree({ ...base, type, nom: nom.trim(), lat: position?.lat ?? null, lon: position?.lon ?? null, depart_at: type === 'depart' ? vers(depart) : null, duree_min: dureeMin, nuit: nuitLibre ? { ...(base.nuit ?? NUIT_DEFAUT), heure_limite: arrivee || null } : (base.nuit ?? NUIT_DEFAUT), hotel: base.hotel ?? { prix_nuit_cents: null, nuits: 1, lien: '' } })
    const liste = etapes.map(versEntree)
    if (edition) {
      const i = etapes.findIndex((x) => x.id === edition.id)
      if (edition.type !== type && (type === 'destination' || edition.type === 'destination')) {
        liste.splice(i, 1)
        liste.splice(insertion(liste, type, jour), 0, etape)
      } else liste[i] = etape
    } else liste.splice(insertion(liste, type, jour), 0, etape)
    onvalider(liste)
  }
</script>

<form class="voy-form" onsubmit={valider} aria-labelledby="voy-form-titre">
  <div class="voy-form-tete">
    <button type="button" class="voy-icone" aria-label="Retour au voyage" onclick={onannuler}><Icon name="gauche" size={18} /></button>
    <h2 class="voy-titre" id="voy-form-titre">{edition ? 'Modifier l’étape' : 'Nouvelle étape'}</h2>
    {#if contexte}<span class="voy-lab">{contexte}</span>{/if}
  </div>
  {#if types.length > 1}
    <div class="voy-segment" role="group" aria-label="Type d’étape" style:--n={types.length}>
      {#each types as t (t)}<button type="button" aria-pressed={type === t} onclick={() => (type = t)}>{TYPES[t]}</button>{/each}
    </div>
  {/if}
  <div class="voy-champ">
    <span>Lieu{type === 'nuit' ? ' (facultatif)' : ''}</span>
    <RechercheLieu valeur={position?.nom ?? ''} placeholder="Ville, adresse…" onchoix={(l) => onlieu(l)} note={position ? `Point : ${position.lat.toFixed(4)}, ${position.lon.toFixed(4)} · touchez la carte pour le déplacer` : 'ou touchez la carte pour poser un point'} />
    {#if type === 'nuit' && position}<button type="button" class="plbls-button plbls-button--lien" onclick={() => onlieu(null)}>Placer plutôt d’après l’heure d’arrivée</button>{/if}
  </div>
  <label class="voy-champ">Nom affiché<input class="plbls-input" maxlength="120" placeholder={TYPES[type]} bind:value={nom} /></label>
  {#if type === 'depart'}
    <label class="voy-champ">Date et heure du départ<ChampDate type="datetime-local" required bind:value={depart} /></label>
  {:else if type === 'arret'}
    <label class="voy-champ">Durée de l’arrêt<select class="plbls-input" bind:value={dureeMin}>{#each DUREES as d (d)}<option value={d}>{d < 60 ? `${d} min` : `${Math.floor(d / 60)} h${d % 60 ? ` ${d % 60}` : ''}`}</option>{/each}</select></label>
  {:else if type === 'passage'}
    <p class="voy-lab">Un point de passage oriente l’itinéraire sans arrêt.</p>
  {:else if type === 'nuit' && !position}
    <label class="voy-champ">Arriver à l’hôtel vers<ChampDate type="time" bind:value={arrivee} /></label>
    <p class="voy-lab">La nuit se place là où vous serez à cette heure ; l’app propose ensuite les hôtels autour. Durée de conduite et distance maximales se règlent après l’ajout.</p>
  {/if}
  {#if erreur}<p class="voy-erreur" role="alert">{erreur}</p>{/if}
  <div class="voy-actions">
    {#if edition && onsupprimer && edition.type !== 'depart'}<button type="button" class="plbls-button plbls-button--discret plbls-button--danger" onclick={onsupprimer}>Supprimer</button>{/if}
    <span class="grow"></span>
    <button type="button" class="plbls-button plbls-button--contour" onclick={onannuler}>Annuler</button>
    <button type="submit" class="plbls-button" disabled={enCours}>{edition ? 'Enregistrer' : 'Ajouter l’étape'}</button>
  </div>
</form>
