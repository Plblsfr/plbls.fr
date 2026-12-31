<script lang="ts">
  import { Attente, Bouton, confirmer } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { api } from '../../../apps/estompe/lib/api'
  import { lienPublic } from '../../../socle/lib/config'
  import { Lecture } from '../../../socle/lib/lecture.svelte'
  import { SUPPRESSION_COMPTE } from '../../../socle/lib/signalements'
  import { messageOf, notify } from '../../../socle/lib/ui'
  import { reportPlatform } from '../../../socle/lib/platform'

  const demandes = new Lecture(() => api.myReports(), 'Tes demandes n’ont pas pu être lues.')
  onMount(() => void demandes.lire())
  const enCours = $derived(demandes.data?.find((r) => r.category === SUPPRESSION_COMPTE && ['new', 'in_progress'].includes(r.status)))
  let occupe = $state(false)

  async function demander() {
    if (!(await confirmer({ titre: 'Supprimer ton compte ?', message: 'Ta demande est envoyée à l’administrateur et traitée sous un mois. Ton compte et tes données de tous les services Plbls seront alors effacés ou rendus anonymes. Ensuite, on ne pourra pas revenir en arrière.', action: 'Demander la suppression', destructif: true }))) return
    occupe = true
    try {
      await api.sendReport({ service: 'estompe', title: 'Supprimer mon compte', description: 'Demande envoyée depuis Paramètres › Compte.', category: SUPPRESSION_COMPTE, platform: reportPlatform(), tech: {}, logs: '' })
      notify.ok('Demande de suppression envoyée')
      await demandes.lire()
    } catch (e) {
      notify.fail(messageOf(e, 'La demande n’a pas pu être envoyée.'))
    } finally {
      occupe = false
    }
  }
</script>

<div class="p-ligne">
  {#if demandes.data}
    <span class="p-grow"><span class="p-nom">Supprimer mon compte</span><span class="v-note">{#if enCours}Demande envoyée le {new Date(enCours.created_at).toLocaleDateString('fr-FR', { dateStyle: 'long' })}, traitée sous un mois. Tu peux la suivre dans Signalements.{:else}Ton compte et tes données sont effacés sous un mois. <a href={lienPublic('confidentialite.html#suppression')} target="_blank" rel="noopener noreferrer">Ce qui est effacé ou gardé</a>{/if}</span></span>
    {#if !enCours}<Bouton variante="contour" compact {occupe} aria-label="Supprimer mon compte" onclick={demander}>Supprimer</Bouton>{/if}
  {:else}
    <Attente texte="Lecture de tes demandes…" erreur={demandes.erreur} reessayer={demandes.lire} />
  {/if}
</div>
