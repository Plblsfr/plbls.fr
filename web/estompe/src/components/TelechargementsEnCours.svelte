<script lang="ts">
  import { Icon, BoutonIcone } from '@plbls/ui-svelte'
  import { formatSize } from '../lib/format'
  import { dureeLisible, telechargements, tempsRestant, type Telechargement } from '../lib/telechargements.svelte'

  const visibles = $derived(telechargements.liste.filter((t) => t.debut !== null))

  function detail(t: Telechargement): string {
    const quantite = t.total ? `${formatSize(t.recu)} sur ${formatSize(t.total)}` : formatSize(t.recu)
    const reste = tempsRestant(t)
    return [quantite, t.debit > 0 ? `${formatSize(t.debit)}/s` : '', reste === null ? '' : `encore ${dureeLisible(reste)}`].filter(Boolean).join(' · ')
  }
</script>

{#if visibles.length}
  <div class="tlc" role="status" aria-label="Téléchargements en cours">
    {#each visibles as t (t.id)}
      {@const part = t.total ? Math.min(1, t.recu / t.total) : 0}
      <div class="tlc-ligne">
        <span class="tlc-ico" aria-hidden="true"><Icon name="telecharge" size={16} /></span>
        <span class="tlc-texte">
          <strong class="truncate" title={t.nom}>{t.nom}</strong>
          <span class="tlc-detail">{detail(t)}</span>
        </span>
        <BoutonIcone icone="x" label="Annuler le téléchargement de {t.nom}" titre="Annuler" taille="sm" tailleIcone={16} onclick={t.annuler} />
        <span class="v-prog tlc-prog" class:tlc-indefini={!t.total} aria-hidden="true"><i style:width="{t.total ? Math.round(part * 100) : 100}%"></i></span>
      </div>
    {/each}
  </div>
{/if}

<style>
  .tlc { position: fixed; z-index: var(--z-notification); left: max(var(--espace-3), env(safe-area-inset-left)); bottom: max(var(--espace-3), env(safe-area-inset-bottom)); display: flex; flex-direction: column; gap: var(--espace-2); width: min(360px, calc(100vw - 2 * var(--espace-3))); }
  .tlc-ligne { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: var(--espace-2) 10px; padding: 10px 12px; border-radius: var(--r); background: var(--papier); color: var(--encre); box-shadow: 0 6px 24px color-mix(in srgb, var(--encre) 18%, transparent); font-size: 13px; line-height: 1.35; }
  .tlc-ico { display: grid; place-items: center; width: 28px; height: 28px; border-radius: var(--r-s); background: var(--encre); color: var(--papier); }
  .tlc-texte { display: flex; flex-direction: column; min-width: 0; }
  .tlc-detail { color: var(--encre-2); font-variant-numeric: tabular-nums; }
  .tlc-prog { grid-column: 1 / -1; height: 4px; }
  .tlc-indefini > i { opacity: 0.35; }
  @media (pointer: coarse) { .tlc-ligne :global(.v-ib) { min-width: 44px; min-height: 44px; } }
</style>
