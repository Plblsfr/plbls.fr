<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import type { Snippet } from 'svelte'

  let { ouverte, retour, gauche, droite }: { ouverte: boolean; retour: { label: string; href: string }; gauche: Snippet; droite: Snippet } = $props()
</script>

<div class="cote" class:detail={ouverte}>
  <div class="ad-col liste">{@render gauche()}</div>
  <div class="ad-col fiche">
    <a class="plbls-button plbls-button--compact plbls-button--discret retour" href={retour.href}><Icon name="gauche" size={16} />{retour.label}</a>
    {@render droite()}
  </div>
</div>

<style>
  .cote { display: grid; grid-template-columns: 330px minmax(0, 1fr); gap: 24px; align-items: start; }
  .liste { position: sticky; top: 22px; max-height: calc(100dvh - 150px); }
  .liste > :global(.v-seg) { flex: none; align-self: flex-start; }
  .liste :global(nav) { overflow-y: auto; scrollbar-width: thin; }
  .liste :global(.ad-l) { flex-wrap: nowrap; padding-inline: 14px; }
  .liste :global(.ad-l > .t) { flex-basis: 0; }
  .retour { display: none; align-self: flex-start; }
  @container adm (max-width: 752px) {
    .cote { grid-template-columns: minmax(0, 1fr); }
    .liste { position: static; max-height: none; }
    .liste :global(.ad-l.sel) { background: none; }
    .cote.detail .liste, .cote:not(.detail) .fiche { display: none; }
    .retour { display: inline-flex; }
  }
</style>
