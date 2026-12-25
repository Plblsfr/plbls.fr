<script lang="ts">
  import { Attente, Icon, confirmer, Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { Lecture } from '../../lib/lecture.svelte'
  import { notify } from '../../lib/ui'
  import type { Carburant, Vehicule } from './api'
  import { CARBURANTS } from './feuille'
  import { voyages } from './voyages.svelte'

  const CLASSES = ['Classe 1 · véhicule léger', 'Classe 2 · intermédiaire', 'Classe 3 · poids lourd 2 essieux', 'Classe 4 · poids lourd 3 essieux et plus', 'Classe 5 · deux-roues']

  let choisi = $state<string>('')
  let nom = $state('')
  let carburant = $state<Carburant>('gazole')
  let conso = $state('5,5')
  let autonomie = $state('700')
  let classe = $state(1)
  let defaut = $state(false)
  let envoi = $state(false)
  let erreur = $state('')

  const lecture = new Lecture(async () => { await voyages.chargerVehicules(); return true }, 'Impossible de lire tes véhicules pour le moment.')
  $effect(() => { untrack(() => void lecture.lire()) })

  function editer(v: Vehicule | null) {
    choisi = v?.id ?? 'nouveau'
    nom = v?.nom ?? ''
    carburant = v?.carburant ?? 'gazole'
    conso = v ? String(v.conso_l_100).replace('.', ',') : '5,5'
    autonomie = String(v?.autonomie_km ?? 700)
    classe = v?.classe_peage ?? 1
    defaut = !!v && voyages.vehiculeDefaut === v.id
    erreur = ''
  }

  $effect(() => { if (!choisi && voyages.vehicules.length) editer(voyages.vehicules[0]) })

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault()
    const c = Number(conso.replace(',', '.'))
    const a = Number(autonomie)
    if (!nom.trim() || nom.length > 60) return void (erreur = 'Donne un nom de 1 à 60 caractères.')
    if (!(c > 0 && c <= 40)) return void (erreur = 'La consommation va de 0,1 à 40 L/100 km.')
    if (!Number.isInteger(a) || a < 50 || a > 3000) return void (erreur = 'L’autonomie va de 50 à 3 000 km.')
    envoi = true
    try {
      const v = await voyages.enregistrerVehicule({ nom: nom.trim(), carburant, conso_l_100: c, autonomie_km: a, classe_peage: classe }, choisi === 'nouveau' ? undefined : choisi)
      if (defaut) voyages.choisirVehiculeDefaut(v.id)
      else if (voyages.vehiculeDefaut === v.id) voyages.choisirVehiculeDefaut('')
      choisi = v.id
      notify.ok('Véhicule enregistré.')
    } catch (err) {
      notify.error(err, 'Le véhicule n’a pas pu être enregistré')
    } finally {
      envoi = false
    }
  }

  async function supprimer() {
    const v = voyages.vehicules.find((x) => x.id === choisi)
    if (!v || !(await confirmer({ titre: `Supprimer « ${v.nom} » ?`, message: 'Les voyages qui l’utilisent garderont leurs étapes ; leur coût de carburant ne sera plus calculé tant qu’aucun véhicule n’est choisi.', action: 'Supprimer', destructif: true }))) return
    try {
      await voyages.supprimerVehicule(v.id)
      choisi = ''
      notify.ok('Véhicule supprimé.')
    } catch (err) {
      notify.error(err, 'Le véhicule n’a pas pu être supprimé')
    }
  }
</script>

<div class="voy-page" use:garderPlace>
  <div class="voy-page-col">
    <a class="voy-retour" href={hrefs.voyages()} data-retour><Icon name="gauche" size={18} />Mes voyages</a>
    <h1 class="voy-titre voy-titre--grand">Mes véhicules</h1>
    <p class="voy-intro">La consommation et le carburant servent au coût d’essence ; l’autonomie, aux pleins conseillés ; la classe, au tarif du péage.</p>
    {#if !lecture.data}
      <Attente erreur={lecture.erreur} reessayer={lecture.lire} texte="Lecture de tes véhicules…" />
    {:else}
    <div class="voy-vehicules">
      <div class="voy-vehicules-liste">
        {#each voyages.vehicules as v (v.id)}
          <button type="button" class="voy-vehicule" aria-pressed={choisi === v.id} onclick={() => editer(v)}>
            <Icon name="voiture" size={28} />
            <span class="voy-vehicule-texte">
              <span class="voy-vehicule-nom">{v.nom}{#if voyages.vehiculeDefaut === v.id}<span class="voy-badge">par défaut</span>{/if}</span>
              <span class="voy-lab">{CARBURANTS[v.carburant]} · {String(v.conso_l_100).replace('.', ',')} L/100 · {v.autonomie_km} km d’autonomie{v.classe_peage > 1 ? ` · classe ${v.classe_peage}` : ''}</span>
            </span>
          </button>
        {/each}
        <Bouton variante="contour" onclick={() => editer(null)}><Icon name="plus" size={16} />Ajouter un véhicule</Bouton>
      </div>
      {#if choisi}
        <form class="voy-surface voy-vehicule-form" onsubmit={enregistrer}>
          <h2 class="voy-titre">{choisi === 'nouveau' ? 'Nouveau véhicule' : nom || 'Véhicule'}</h2>
          <label class="voy-champ voy-champ--large">Nom<input class="plbls-input" maxlength="60" required bind:value={nom} /></label>
          <label class="voy-champ">Carburant<select class="plbls-input" bind:value={carburant}>{#each Object.entries(CARBURANTS) as [cle, label] (cle)}<option value={cle}>{label}</option>{/each}</select></label>
          <label class="voy-champ">Consommation (L/100 km)<input class="plbls-input" inputmode="decimal" required bind:value={conso} /></label>
          <label class="voy-champ">Autonomie (km)<input class="plbls-input" inputmode="numeric" required bind:value={autonomie} /></label>
          <label class="voy-champ">Classe de péage<select class="plbls-input" bind:value={classe}>{#each CLASSES as label, i (i)}<option value={i + 1}>{label}</option>{/each}</select></label>
          <Interrupteur class="voy-champ--large" bind:checked={defaut}>Véhicule par défaut des nouveaux voyages</Interrupteur>
          {#if erreur}<p class="voy-erreur voy-champ--large" role="alert">{erreur}</p>{/if}
          <div class="voy-actions voy-champ--large">
            {#if choisi !== 'nouveau'}<Bouton variante="discret" danger onclick={supprimer}>Supprimer</Bouton>{/if}
            <Bouton type="submit" disabled={envoi}>{envoi ? 'Enregistrement…' : 'Enregistrer'}</Bouton>
          </div>
        </form>
      {:else}
        <p class="v-note">Ajoute un véhicule pour estimer le carburant et les pleins.</p>
      {/if}
    </div>
    {/if}
  </div>
</div>
