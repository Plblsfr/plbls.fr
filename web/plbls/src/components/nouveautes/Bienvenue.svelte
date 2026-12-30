<script lang="ts">
  import { Bouton, fermableParRetour, pieger } from '@plbls/ui-svelte'
  import { imageIllustration } from '../../../../apps/estompe/lib/nouveautes.svelte'
  import type { ChangelogEntry } from '../../../../apps/estompe/lib/types'

  let { note, onfermer, onnote, apercu = false }: { note: Pick<ChangelogEntry, 'version' | 'big_number' | 'illustration' | 'welcome'>; onfermer: () => void; onnote: () => void; apercu?: boolean } = $props()

  let etape = $state(0)
  const courante = $derived(note.welcome[Math.min(etape, note.welcome.length - 1)])
  const derniere = $derived(etape >= note.welcome.length - 1)

  $effect(() => (apercu ? undefined : fermableParRetour(onfermer)))
  const touche = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); onfermer() } }
</script>

{#snippet contenu()}
  <div class="bv-haut">
    {#if note.version}<span class="bv-v">Plbls {note.version}</span>{/if}
    {#if note.big_number}<p class="bv-chiffre" aria-hidden="true">{note.big_number}</p>{/if}
    <img class="bv-illu" src={imageIllustration(note.illustration)} alt="" />
  </div>
  <section class="bv-carte" aria-live="polite">
    <h2 id={apercu ? undefined : 'bv-titre'}>{courante.title}</h2>
    {#if courante.text}<p>{courante.text}</p>{/if}
    <div class="bv-pied">
      {#if note.welcome.length > 1}
        <span class="bv-points" aria-label="Étape {etape + 1} sur {note.welcome.length}">
          {#each note.welcome as _, i (i)}<span class="bv-point" class:on={i === etape}></span>{/each}
        </span>
      {/if}
      <span class="bv-actions">
        <Bouton variante="discret" onclick={onfermer}>Plus tard</Bouton>
        {#if derniere}
          <Bouton onclick={onnote}>Voir les nouveautés</Bouton>
        {:else}
          <Bouton onclick={() => etape++}>Suivant</Bouton>
        {/if}
      </span>
    </div>
  </section>
{/snippet}

{#if apercu}
  <div class="bv bv-apercu" role="group" aria-label="Aperçu de l'écran de bienvenue">{@render contenu()}</div>
{:else}
  <div class="bv" role="dialog" aria-modal="true" aria-labelledby="bv-titre" tabindex="-1" use:pieger onkeydown={touche}>{@render contenu()}</div>
{/if}

<style>
  .bv { position: fixed; inset: 0; z-index: 1000; display: flex; flex-direction: column; align-items: center; overflow: auto; background: #2b2740; color: #fbf3ea; outline: none; }
  .bv-apercu { position: relative; inset: auto; z-index: auto; border-radius: 24px; overflow: hidden; }
  .bv-haut { display: flex; flex-direction: column; align-items: center; width: 100%; max-width: 560px; padding: max(32px, env(safe-area-inset-top)) 0 0; box-sizing: border-box; }
  .bv-v { font-family: var(--f-mono); font-size: 12px; letter-spacing: 0.14em; text-transform: uppercase; color: #d9cfe8; }
  .bv-chiffre { margin: 18px 0 0; font-family: var(--f-titre); font-size: clamp(110px, 30vw, 180px); line-height: 0.82; font-weight: 800; letter-spacing: -0.06em; color: #f6c6d6; }
  .bv-illu { display: block; width: 100%; height: auto; margin-top: 8px; }
  .bv-carte { display: flex; flex-direction: column; gap: 12px; width: min(100% - 32px, 520px); box-sizing: border-box; margin: -28px 0 max(24px, env(safe-area-inset-bottom)); padding: 26px 24px 22px; border-radius: 28px; background: #fbf6ee; color: #2b2740; box-shadow: 0 12px 40px rgb(20 16 40 / 0.35); }
  .bv-carte h2 { margin: 0; font-family: var(--f-titre); font-size: clamp(26px, 7vw, 34px); line-height: 1.05; font-weight: 800; letter-spacing: -0.02em; overflow-wrap: anywhere; }
  .bv-carte p { margin: 0; font-size: 16px; line-height: 1.5; color: #4a3d55; white-space: pre-line; overflow-wrap: anywhere; }
  .bv-pied { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; margin-top: 8px; }
  .bv-points { display: flex; gap: 6px; }
  .bv-point { width: 8px; height: 8px; border-radius: 4px; background: #d6cbe0; transition: width var(--d, 0.2s) ease; }
  .bv-point.on { width: 24px; background: #3a3550; }
  .bv-actions { display: flex; gap: 8px; margin-left: auto; }
</style>
