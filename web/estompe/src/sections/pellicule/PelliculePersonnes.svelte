<script lang="ts">
  import { Alerte, Bouton, EtatVide, Loader, pluriel } from '@plbls/ui-svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { analyseur } from './analyseur.svelte'
  import PelliculeAnalyse from './PelliculeAnalyse.svelte'
  import PelliculeVisage from './PelliculeVisage.svelte'
  import { pellicule } from './pellicule.svelte'

  $effect(() => { if (!pellicule.personnes) void pellicule.chargerPersonnes() })
  $effect(() => { if (!analyseur.enCours && analyseur.restants === 0) void pellicule.chargerPersonnes() })
</script>

<section class="pel-page">
  <PelliculeAnalyse />
  {#if pellicule.erreurPersonnes}
    <Alerte ton="danger">{pellicule.erreurPersonnes}{#snippet action()}<Bouton variante="lien" compact onclick={() => pellicule.chargerPersonnes()}>Réessayer</Bouton>{/snippet}</Alerte>
  {:else if !pellicule.personnes}
    <Loader text="Chargement" />
  {:else if !pellicule.personnes.length}
    <EtatVide icone="gens" titre="Aucun visage regroupé pour l’instant" texte="Les visages sont reconnus sur ton appareil, dans l’app Estompe pour Windows ou Android. Une personne apparaît dès qu’elle est sur deux photos." />
  {:else}
    <ul class="pel-personnes">
      {#each pellicule.personnes as p (p.id)}
        <li>
          <a class="pel-personne" href={hrefs.pellicule('personnes', p.id)}>
            <PelliculeVisage id={p.cover_id} box={p.cover_box} />
            <strong class="v-ell">{p.name ?? 'Sans nom'}</strong>
            <small>{pluriel(p.count, 'élément')}</small>
          </a>
        </li>
      {/each}
    </ul>
  {/if}
</section>
