<script lang="ts">
  import type { Snippet } from 'svelte'
  import BoutonIcone from './BoutonIcone.svelte'
  import Icon, { type IconName } from './Icon.svelte'

  type Props = {
    icone: IconName
    children: Snippet
    onclick?: () => void
    action?: Snippet
    onecarter?: () => void
    labelEcarter?: string
  }

  let { icone, children, onclick, action, onecarter, labelEcarter = 'Écarter cette annonce' }: Props = $props()
</script>

<div class="annonce" role="status">
  <span class="annonce-icone" aria-hidden="true"><Icon name={icone} size={18} /></span>
  {#if onclick}<button type="button" class="annonce-lien" {onclick}><span class="annonce-texte">{@render children()}</span></button>
  {:else}<span class="annonce-texte">{@render children()}</span>{/if}
  {#if action}<span class="annonce-action">{@render action()}</span>{/if}
  {#if onecarter}<BoutonIcone icone="x" label={labelEcarter} class="annonce-ecarter" onclick={onecarter} />{/if}
</div>

<style>
  .annonce { display: flex; align-items: center; min-width: 0; min-height: 44px; padding: 5px 0 5px 12px; border-radius: var(--r); background: var(--surface); box-shadow: inset 0 0 0 1.5px var(--rose); color: var(--encre); font-size: 14px; line-height: 1.3; }
  .annonce-icone { display: grid; place-items: center; flex: none; margin-right: 8px; color: var(--rose-texte); }
  .annonce > :is(.annonce-texte, .annonce-lien) { flex: 1; min-width: 0; }
  .annonce-texte { display: -webkit-box; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; }
  .annonce-lien { align-self: stretch; padding: 0; border: 0; border-radius: var(--r-xs); background: transparent; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .annonce-lien:hover { text-decoration: underline; text-decoration-color: var(--rose-fonce); }
  .annonce-lien:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .annonce-action { flex: none; margin-left: 8px; }
  .annonce-action:last-child { margin-right: 6px; }
  .annonce :global(.annonce-ecarter) { width: 44px; height: 44px; margin-block: -5px; }
</style>
