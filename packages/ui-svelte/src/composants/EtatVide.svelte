<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'

  type Props = {
    icone?: IconName
    titre?: string
    texte?: string
    discret?: boolean
    class?: string
    children?: Snippet
    action?: Snippet
  }

  let { icone, titre, texte, discret = false, class: classe = '', children, action }: Props = $props()
</script>

{#if discret}
  <p class="v-note etat-vide-discret {classe}">{#if children}{@render children()}{:else}{texte}{/if}</p>
{:else}
  <div class="v-empty {classe}">
    {#if icone}<Icon name={icone} size={28} />{/if}
    {#if titre}<h3 class="etat-vide-titre">{titre}</h3>{/if}
    {#if children || texte}<p class="v-note">{#if children}{@render children()}{:else}{texte}{/if}</p>{/if}
    {#if action}{@render action()}{/if}
  </div>
{/if}

<style>
  .etat-vide-titre { margin: 0; font-family: var(--f-texte); font-size: 15px; font-weight: 700; letter-spacing: 0; }
  .etat-vide-discret { margin: 0; }
</style>
