<script lang="ts">
  import { Bouton, Interrupteur, confirmer } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { notify } from '../../socle/lib/ui'
  import type { Carburant, Vehicule } from './api'
  import { CARBURANTS } from './feuille'
  import { voyages } from './voyages.svelte'

  let { vehicule = null, titre = '', class: classe = '', onenregistre, onsupprime }: { vehicule?: Vehicule | null; titre?: string; class?: string; onenregistre?: (v: Vehicule) => unknown; onsupprime?: () => void } = $props()

  const CLASSES = ['Classe 1 · véhicule léger', 'Classe 2 · intermédiaire', 'Classe 3 · poids lourd 2 essieux', 'Classe 4 · poids lourd 3 essieux et plus', 'Classe 5 · deux-roues']

  const v = untrack(() => vehicule)
  let id = $state(v?.id)
  let nom = $state(v?.nom ?? '')
  let carburant = $state<Carburant>(v?.carburant ?? 'gazole')
  let conso = $state(v ? String(v.conso_l_100).replace('.', ',') : '5,5')
  let autonomie = $state(String(v?.autonomie_km ?? 700))
  let classePeage = $state(v?.classe_peage ?? 1)
  let defaut = $state(!!v && untrack(() => voyages.vehiculeDefaut) === v.id)
  let envoi = $state(false)
  let erreur = $state('')

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault()
    erreur = ''
    const c = Number(conso.replace(',', '.'))
    const a = Number(autonomie)
    if (!nom.trim() || nom.length > 60) return void (erreur = 'Donne un nom de 1 à 60 caractères.')
    if (!(c > 0 && c <= 40)) return void (erreur = 'La consommation va de 0,1 à 40 L/100 km.')
    if (!Number.isInteger(a) || a < 50 || a > 3000) return void (erreur = 'L’autonomie va de 50 à 3 000 km.')
    envoi = true
    try {
      const r = await voyages.enregistrerVehicule({ nom: nom.trim(), carburant, conso_l_100: c, autonomie_km: a, classe_peage: classePeage }, id)
      if (defaut) voyages.choisirVehiculeDefaut(r.id)
      else if (voyages.vehiculeDefaut === r.id) voyages.choisirVehiculeDefaut('')
      id = r.id
      notify.ok('Véhicule enregistré.')
      await onenregistre?.(r)
    } catch (err) {
      notify.error(err, 'Le véhicule n’a pas pu être enregistré')
    } finally {
      envoi = false
    }
  }

  async function supprimer() {
    const x = voyages.vehicules.find((y) => y.id === id)
    if (!x || !(await confirmer({ titre: `Supprimer « ${x.nom} » ?`, message: 'Les voyages qui l’utilisent garderont leurs étapes ; leur coût de carburant ne sera plus calculé tant qu’aucun véhicule n’est choisi.', action: 'Supprimer', destructif: true }))) return
    try {
      await voyages.supprimerVehicule(x.id)
      notify.ok('Véhicule supprimé.')
      onsupprime?.()
    } catch (err) {
      notify.error(err, 'Le véhicule n’a pas pu être supprimé')
    }
  }
</script>

<form class="voy-vehicule-form {classe}" onsubmit={enregistrer}>
  {#if titre}<h2 class="voy-titre voy-champ--large">{titre}</h2>{/if}
  <label class="voy-champ voy-champ--large">Nom<input class="plbls-input" maxlength="60" required bind:value={nom} /></label>
  <label class="voy-champ">Carburant<select class="plbls-select" bind:value={carburant}>{#each Object.entries(CARBURANTS) as [cle, label] (cle)}<option value={cle}>{label}</option>{/each}</select></label>
  <label class="voy-champ">Consommation (L/100 km)<input class="plbls-input" inputmode="decimal" required bind:value={conso} /></label>
  <label class="voy-champ">Autonomie (km)<input class="plbls-input" inputmode="numeric" required bind:value={autonomie} /></label>
  <label class="voy-champ">Classe de péage<select class="plbls-select" bind:value={classePeage}>{#each CLASSES as label, i (i)}<option value={i + 1}>{label}</option>{/each}</select></label>
  <Interrupteur class="voy-champ--large" bind:checked={defaut}>Véhicule par défaut des nouveaux voyages</Interrupteur>
  {#if erreur}<p class="voy-erreur voy-champ--large" role="alert">{erreur}</p>{/if}
  <div class="v-actions voy-actions voy-champ--large">
    {#if vehicule}<Bouton variante="discret" danger onclick={supprimer}>Supprimer</Bouton>{/if}
    <Bouton type="submit" disabled={envoi}>{envoi ? 'Enregistrement…' : 'Enregistrer'}</Bouton>
  </div>
</form>
