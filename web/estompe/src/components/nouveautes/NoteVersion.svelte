<script lang="ts">
  import Icon from '../Icon.svelte'
  import { RUBRIQUES, dateNote, decouperLigne, titreNote } from '../../lib/nouveautes.svelte'
  import type { ChangelogEntry } from '../../lib/types'

  let { note, nouvelle = false, vedette = true }: { note: Pick<ChangelogEntry, 'version' | 'title' | 'intro' | 'new' | 'improvements' | 'fixes' | 'published_at'>; nouvelle?: boolean; vedette?: boolean } = $props()

  const ICONES = { new: 'etincelle', improvements: 'tendance', fixes: 'ok' } as const
  const rubriques = $derived(RUBRIQUES.filter((r) => note[r.cle].length))
  const date = $derived(note.published_at ? dateNote(note.published_at) : 'Brouillon')
  const sousTitre = $derived(note.title && note.version ? `v${note.version}` : '')
</script>

{#snippet compteurs()}
  {#if rubriques.length}
    <ul class="nv-compteurs" aria-label="Résumé">
      {#each rubriques as r (r.cle)}<li class="nv-c nv-{r.cle}"><Icon name={ICONES[r.cle]} size={13} /><b>{note[r.cle].length}</b> {note[r.cle].length > 1 ? r.titre.toLowerCase() : r.titre.toLowerCase().slice(0, -1)}</li>{/each}
    </ul>
  {/if}
{/snippet}

{#snippet corps()}
  {#each rubriques as r (r.cle)}
    <section class="nv-rub nv-{r.cle}">
      <h4 class="nv-rub-t"><span class="nv-ico" aria-hidden="true"><Icon name={ICONES[r.cle]} size={15} /></span>{r.titre}<span class="nv-nb">{note[r.cle].length}</span></h4>
      <ul class="nv-lignes">
        {#each note[r.cle] as l, i (i)}
          {@const d = decouperLigne(l)}
          <li>{#if d.sujet}<span class="nv-sujet">{d.sujet}</span>{/if}<span class="nv-texte">{d.texte}</span></li>
        {/each}
      </ul>
    </section>
  {/each}
{/snippet}

{#if vedette}
  <article class="nv nv-vedette" class:nouvelle data-note>
    <header class="nv-hero">
      <div class="nv-sur">
        <span class="v-eyebrow">{date}</span>
        {#if nouvelle}<span class="nv-neuf"><Icon name="etincelle" size={12} />Nouveau</span>{/if}
      </div>
      <h3 class="nv-titre">{titreNote(note)}</h3>
      {#if sousTitre}<span class="nv-version v-mono">{sousTitre}</span>{/if}
      {#if note.intro}<p class="nv-intro">{note.intro}</p>{/if}
      {@render compteurs()}
    </header>
    {#if rubriques.length}<div class="nv-corps">{@render corps()}</div>{/if}
  </article>
{:else}
  <details class="nv nv-pliee" class:nouvelle open={nouvelle} data-note>
    <summary class="nv-resume">
      <span class="nv-resume-t">
        <span class="nv-titre-p">{titreNote(note)}{#if nouvelle}<span class="nv-neuf"><Icon name="etincelle" size={12} />Nouveau</span>{/if}</span>
        <span class="v-mono nv-date">{#if sousTitre}{sousTitre} · {/if}{date}</span>
      </span>
      <span class="nv-chevron" aria-hidden="true"><Icon name="bas" size={18} /></span>
      {@render compteurs()}
    </summary>
    <div class="nv-corps">
      {#if note.intro}<p class="nv-intro">{note.intro}</p>{/if}
      {@render corps()}
    </div>
  </details>
{/if}

<style>
  .nv { --nv-new: var(--rose-texte); --nv-new-fond: var(--rose-doux); --nv-improvements: var(--info); --nv-improvements-fond: var(--info-fond); --nv-fixes: var(--ok); --nv-fixes-fond: var(--ok-fond);
    display: flex; flex-direction: column; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); min-width: 0; overflow: hidden; }
  .nv.nouvelle { box-shadow: inset 0 0 0 1.5px var(--rose), var(--o2); }

  .nv-hero { display: flex; flex-direction: column; gap: 8px; padding: 22px 24px 20px; background: radial-gradient(120% 140% at 0% 0%, var(--rose-doux) 0%, transparent 60%), linear-gradient(180deg, var(--surface-2), var(--surface)); border-bottom: 1px solid var(--trait); }
  .nv-sur { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .nv-sur .v-eyebrow { color: var(--encre-2); }
  .nv-neuf { display: inline-flex; align-items: center; gap: 4px; height: 20px; padding: 0 8px; border-radius: var(--r-p); background: var(--rose); color: var(--encre); font-size: 11px; font-weight: 700; letter-spacing: 0.01em; white-space: nowrap; }
  .nv-titre { margin: 0; font-family: var(--f-titre); font-size: clamp(24px, 4vw, 32px); line-height: 1.1; font-weight: 750; letter-spacing: -0.03em; overflow-wrap: anywhere; }
  .nv-version { color: var(--gris); font-size: 12px; }
  .nv-intro { margin: 2px 0 0; max-width: 62ch; color: var(--encre-2); font-size: 15px; line-height: 1.55; white-space: pre-line; overflow-wrap: anywhere; }

  .nv-compteurs { list-style: none; margin: 4px 0 0; padding: 0; display: flex; gap: 6px; flex-wrap: wrap; }
  .nv-c { display: inline-flex; align-items: center; gap: 5px; height: 24px; padding: 0 9px; border-radius: var(--r-p); background: var(--nv-fond); color: var(--nv-encre); font-size: 12px; white-space: nowrap; }
  .nv-c b { font-weight: 700; font-variant-numeric: tabular-nums; }

  .nv-new { --nv-encre: var(--nv-new); --nv-fond: var(--nv-new-fond); }
  .nv-improvements { --nv-encre: var(--nv-improvements); --nv-fond: var(--nv-improvements-fond); }
  .nv-fixes { --nv-encre: var(--nv-fixes); --nv-fond: var(--nv-fixes-fond); }

  .nv-corps { display: flex; flex-direction: column; gap: 22px; padding: 20px 24px 24px; }
  .nv-rub { display: flex; flex-direction: column; gap: 10px; }
  .nv-rub-t { display: flex; align-items: center; gap: 10px; margin: 0; font-family: var(--f-titre); font-size: 15px; font-weight: 700; letter-spacing: -0.01em; }
  .nv-ico { display: grid; place-items: center; width: 28px; height: 28px; border-radius: var(--r-s); background: var(--nv-fond); color: var(--nv-encre); flex: none; }
  .nv-nb { margin-left: auto; color: var(--gris); font-family: var(--f-mono); font-size: 12px; font-weight: 400; }
  .nv-lignes { list-style: none; margin: 0; padding: 0 0 0 13px; display: flex; flex-direction: column; border-left: 2px solid var(--nv-fond); }
  .nv-lignes li { position: relative; display: flex; align-items: baseline; flex-wrap: wrap; gap: 4px 8px; padding: 7px 0 7px 12px; line-height: 1.5; overflow-wrap: anywhere; }
  .nv-lignes li::before { content: ''; position: absolute; left: -19px; top: 15px; width: 8px; height: 8px; border-radius: 50%; background: var(--surface); box-shadow: inset 0 0 0 2px var(--nv-encre); }
  .nv-lignes li + li { border-top: 1px dashed var(--trait); }
  .nv-sujet { display: inline-flex; align-items: center; height: 20px; padding: 0 7px; border-radius: var(--r-xs); background: var(--papier-2); color: var(--encre-2); font-size: 11px; font-weight: 700; letter-spacing: 0.02em; white-space: nowrap; }
  .nv-texte { flex: 1 1 16rem; min-width: 0; }

  .nv-resume { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 8px 12px; padding: 14px 18px; cursor: pointer; list-style: none; }
  .nv-resume::-webkit-details-marker { display: none; }
  .nv-resume:hover { background: var(--surface-2); }
  .nv-resume:focus-visible { outline: var(--focus); outline-offset: -2px; border-radius: var(--r-l); }
  .nv-resume-t { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .nv-titre-p { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-family: var(--f-titre); font-size: 17px; font-weight: 700; letter-spacing: -0.02em; overflow-wrap: anywhere; }
  .nv-date { color: var(--gris); font-size: 12px; }
  .nv-chevron { display: grid; place-items: center; width: 32px; height: 32px; border-radius: 50%; background: var(--papier-2); color: var(--encre-2); transition: transform var(--d, 0.2s) ease; }
  .nv-pliee[open] .nv-chevron { transform: rotate(180deg); }
  .nv-resume .nv-compteurs { grid-column: 1 / -1; margin: 0; }
  .nv-pliee[open] .nv-resume { border-bottom: 1px solid var(--trait); }
  .nv-pliee .nv-corps { padding-top: 18px; }

  @media (max-width: 560px) {
    .nv-hero { padding: 18px 16px 16px; }
    .nv-corps { padding: 16px 16px 20px; }
    .nv-resume { padding: 12px 14px; }
  }
</style>
