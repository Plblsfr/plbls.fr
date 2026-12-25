<script lang="ts">
  import { Bouton, Icon, Progression, type IconName } from '@plbls/ui-svelte'
  import { annulerPreparation, editeur } from './montage.svelte'
  import { titreNom } from './replay'
  import { replay } from './replay.svelte'
</script>

{#snippet ligne(icone: IconName, libelle: string, pct: number | null | undefined, arret: string, arreter?: () => void)}
  <div class="rt-ligne">
    <Icon name={icone} size={18} />
    <div class="rt-suivi">
      <span class="rt-texte"><span class="v-ell" role="status">{libelle}</span>{#if typeof pct === 'number'}<span class="v-mono">{pct} %</span>{/if}</span>
      <Progression label={libelle} valeur={pct ?? 0} indetermine={typeof pct !== 'number'} />
    </div>
    {#if arreter}<Bouton variante="contour" compact onclick={arreter}>{arret}</Bouton>{/if}
  </div>
{/snippet}

{#if editeur.preparation || replay.travaux.length}
  <div class="rt" role="group" aria-label="En cours">
    {#if editeur.preparation}{@render ligne('ciseaux', `Préparation de « ${titreNom(editeur.preparation.nom)} »`, editeur.preparation.pct, 'Annuler', annulerPreparation)}{/if}
    {#each replay.travaux as t (t.id)}{@render ligne(t.source ? 'telecharge' : 'envoie', t.libelle, t.pct, t.arret ?? 'Annuler', t.annuler)}{/each}
  </div>
{/if}

<style>
  .rt { flex: none; display: flex; flex-direction: column; max-height: 40vh; overflow-y: auto; border-top: 1px solid var(--trait); background: var(--surface); }
  .rt-ligne { display: flex; align-items: center; gap: 14px; min-width: 0; padding: 10px 24px; }
  .rt-ligne + .rt-ligne { border-top: 1px solid var(--trait); }
  .rt-suivi { display: flex; flex: 1; flex-direction: column; gap: 6px; min-width: 0; font-size: 14px; }
  .rt-texte { display: flex; justify-content: space-between; gap: 12px; min-width: 0; }
</style>
