<script lang="ts">
  import { phraseArr } from './arr'

  let { messages, service, defaut, class: classe = '' }: { messages: (string | null | undefined)[]; service: string; defaut?: string; class?: string } = $props()

  const textes = $derived(messages.filter((m): m is string => !!m?.trim()))
  const phrases = $derived([...new Set(textes.map((m) => phraseArr(m, service, defaut)))])
</script>

{#if textes.length}
  <span class="arr-raisons {classe}">
    {#each phrases as p (p)}<span>{p}</span>{/each}
    {#if textes.some((t) => !phrases.includes(t))}
      <details>
        <summary>Voir le détail</summary>
        {#each textes as t, i (i)}<span class="arr-origine">{t}</span>{/each}
      </details>
    {/if}
  </span>
{/if}

<style>
  .arr-raisons { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; min-width: 0; font-size: 14px; }
  summary { display: inline-flex; align-items: center; min-height: max(24px, var(--cible)); color: var(--gris); text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  summary:focus-visible { outline: none; border-radius: var(--r-xs); box-shadow: var(--anneau); }
  .arr-origine { display: block; color: var(--gris); overflow-wrap: anywhere; }
</style>
