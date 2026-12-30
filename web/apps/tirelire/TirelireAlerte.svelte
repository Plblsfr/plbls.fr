<script lang="ts">
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import { etatBanque } from './banque'
  import { jourMois } from './formats'
  import { tirelire } from './tirelire.svelte'

  const etat = $derived(etatBanque(tirelire.liaisons?.links ?? []))
</script>

<svelte:window onpageshow={() => (tirelire.ouverture = null)} />

{#if etat}
  <div class="tir-banniere">
    <Alerte ton={etat.fini ? 'danger' : 'attention'}>
      {etat.fini ? `Ta banque n’est plus lue depuis le ${jourMois(etat.jour)}.` : `L’accès à ta banque s’arrête le ${jourMois(etat.jour)}.`}
      {#if tirelire.erreurBanque}<span>{tirelire.erreurBanque}</span>{/if}
      {#snippet action()}
        <Bouton compact occupe={tirelire.ouverture === etat.liaison.bank} onclick={() => void tirelire.ouvrirBanque(etat.liaison.bank)}>{tirelire.ouverture === etat.liaison.bank ? 'Ouverture de ta banque…' : etat.fini ? 'Reconnecter' : 'Prolonger'}</Bouton>
      {/snippet}
    </Alerte>
  </div>
{/if}
