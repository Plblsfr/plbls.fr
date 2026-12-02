<script lang="ts">
  import { echeance, etatSonde, libelleRaison, type StatutConsole } from '../lib/statut'

  let { statut }: { statut: StatutConsole } = $props()
  const jusqua = $derived(echeance(statut))
</script>

<dl class="qc-etat">
  <dt>État</dt>
  <dd><span class="v-tag" class:ok={statut.open} class:dgr={!statut.open}>{statut.open ? 'Ouverte' : 'Fermée'}</span>{' '}{libelleRaison(statut)}</dd>
  {#if jusqua}<dt>Ouverture forcée</dt><dd>{jusqua}</dd>{/if}
  {#if statut.gateway !== null || statut.aegis !== null}
    <dt>Sondes</dt>
    <dd>gateway : {etatSonde(statut.gateway)} · aegis : {statut.aegis === null && statut.reason === 'aegis_not_configured' ? 'non configuré' : etatSonde(statut.aegis)}{#if statut.checked_at}{' '}<span class="v-mute">(relevé à {new Date(statut.checked_at).toLocaleTimeString('fr-FR')})</span>{/if}</dd>
  {/if}
</dl>
