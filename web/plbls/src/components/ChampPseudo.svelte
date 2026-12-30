<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import { pseudoPropose } from '../../../socle/lib/format'

  let { pseudo = $bindable(), refuse = $bindable('') }: { pseudo: string; refuse?: string } = $props()
  let champ = $state<HTMLInputElement>()
  const saisi = $derived(pseudo.trim())
  const permis = $derived(/^[A-Za-z0-9_.-]*$/.test(saisi))
  const propose = $derived(permis ? '' : pseudoPropose(saisi))

  $effect(() => { champ?.focus(); champ?.select() })

  function prendre() {
    pseudo = propose
    refuse = ''
    champ?.focus()
  }

  export function verifier(): string {
    refuse = !permis ? 'accents' : saisi.length < 3 ? 'Ton pseudo doit avoir au moins 3 lettres ou chiffres.' : ''
    if (!refuse) return saisi
    champ?.focus()
    return ''
  }
</script>

<div class="plbls-field">
  <label class="plbls-field__label" for="pseudo">Ton pseudo</label>
  <input id="pseudo" class="plbls-input" class:plbls-input--error={!!refuse} bind:this={champ} bind:value={pseudo} oninput={() => (refuse = '')} maxlength="20" autocomplete="nickname" autocapitalize="words" spellcheck="false" aria-describedby="pseudo-aide pseudo-refus" aria-invalid={!!refuse || undefined} required />
  <span class="plbls-field__aide" id="pseudo-aide">3 à 20 lettres ou chiffres, sans accent ni espace.</span>
  <div class="pseudo-refus" id="pseudo-refus" role="status">
    {#if !permis}
      <span>{propose ? 'Les accents et les espaces ne passent pas.' : 'Ces caractères ne passent pas : écris ton pseudo avec des lettres sans accent.'}</span>
      {#if propose}<Bouton variante="contour" onclick={prendre}>Prendre {propose}</Bouton>{/if}
    {:else if refuse && refuse !== 'accents'}<span>{refuse}</span>{/if}
  </div>
</div>

<style>
  .pseudo-refus:empty { display: none; }
  .pseudo-refus { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 12px; margin-top: 6px; font-size: 14px; color: var(--danger); }
</style>
