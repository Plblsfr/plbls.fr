<script lang="ts">
  import { RUBRIQUES, dateNote, titreNote } from '../../lib/nouveautes.svelte'
  import type { ChangelogEntry } from '../../lib/types'

  let { note, nouvelle = false }: { note: Pick<ChangelogEntry, 'version' | 'title' | 'intro' | 'new' | 'improvements' | 'fixes' | 'published_at'>; nouvelle?: boolean } = $props()
</script>

<article class="nv" class:nouvelle data-note>
  <header class="nv-tete">
    <h3 class="nv-titre">{titreNote(note)}</h3>
    {#if nouvelle}<span class="plbls-badge">Nouveau</span>{/if}
    <span class="nv-meta v-mono">{#if note.title && note.version}v{note.version} · {/if}{note.published_at ? dateNote(note.published_at) : 'brouillon'}</span>
  </header>
  {#if note.intro}<p class="nv-intro">{note.intro}</p>{/if}
  {#each RUBRIQUES as r (r.cle)}
    {#if note[r.cle].length}
      <section class="nv-rub nv-{r.cle}">
        <h4 class="v-eyebrow">{r.titre}</h4>
        <ul>{#each note[r.cle] as l, i (i)}<li>{l}</li>{/each}</ul>
      </section>
    {/if}
  {/each}
</article>

<style>
  .nv { display: flex; flex-direction: column; gap: 10px; padding: 16px 18px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); min-width: 0; }
  .nv.nouvelle { box-shadow: inset 0 0 0 1.5px var(--rose), var(--o1); }
  .nv-tete { display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; }
  .nv-titre { margin: 0; font-family: var(--f-titre); font-size: 18px; font-weight: 700; letter-spacing: -0.02em; overflow-wrap: anywhere; }
  .nv-meta { margin-left: auto; color: var(--gris); font-size: 12px; }
  .nv-intro { margin: 0; color: var(--encre-2); line-height: 1.5; white-space: pre-line; overflow-wrap: anywhere; }
  .nv-rub { display: flex; flex-direction: column; gap: 4px; }
  .nv-rub h4 { margin: 0; font-weight: 400; }
  .nv-rub ul { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 4px; line-height: 1.45; overflow-wrap: anywhere; }
  .nv-new li::marker { color: var(--rose); }
  .nv-fixes li::marker { color: var(--ok); }
</style>
