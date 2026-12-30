<script lang="ts">
  import { Icon, type IconName } from '@plbls/ui-svelte'
  import { ETIQUETTES, RUBRIQUES, dateNote, decouperLigne, imageIllustration, majuscule, parSujet, resumeNote, titreNote } from '../../../../apps/estompe/lib/nouveautes.svelte'
  import type { ChangelogEntry } from '../../../../apps/estompe/lib/types'

  type Note = Pick<ChangelogEntry, 'version' | 'title' | 'intro' | 'warning' | 'highlights' | 'new' | 'improvements' | 'fixes' | 'published_at'> & Partial<Pick<ChangelogEntry, 'style' | 'big_number' | 'illustration'>>
  let { note, nouvelle = false, vedette = true }: { note: Note; nouvelle?: boolean; vedette?: boolean } = $props()

  const ICONES: Record<string, IconName> = {
    général: 'etincelle', messagerie: 'bulle', messages: 'bulle', entracte: 'entracte', voyages: 'voyages', profil: 'perso', vocal: 'mic',
    sondages: 'sondage', sillon: 'note', tirelire: 'comptes', sablier: 'stats', griffon: 'notes', notifications: 'cloche',
    apparence: 'pinceau', emojis: 'sourire', administration: 'administration', android: 'mobile', windows: 'ecran',
  }
  const teinte = (sujet: string) => (sujet === 'Général' ? 1 : ([...sujet.toLowerCase()].reduce((h, c) => h * 31 + c.charCodeAt(0), 7) % 5) + 2)

  const rubriques = $derived(RUBRIQUES.filter((r) => note[r.cle].length))
  const groupes = $derived(parSujet(note))
  const une = $derived(note.highlights.map((l) => { const d = decouperLigne(l, 80); return d.sujet ? { titre: d.sujet, texte: majuscule(d.texte) } : { titre: l, texte: '' } }))
  const majeure = $derived(note.style === 'majeure')
  const date = $derived(note.published_at ? dateNote(note.published_at) : 'Brouillon')
  const entete = $derived([titreNote(note) !== `Plbls ${note.version}` && note.version ? `Plbls ${note.version}` : '', date].filter(Boolean).join(' · '))
</script>

{#snippet compteurs()}
  {#if rubriques.length}
    <ul class="nv-compteurs" aria-label="Résumé">
      {#each rubriques as r (r.cle)}<li class="nv-c nv-{r.cle}"><b>{note[r.cle].length}</b> {note[r.cle].length > 1 ? r.titre.toLowerCase() : r.titre.toLowerCase().slice(0, -1)}</li>{/each}
    </ul>
  {/if}
{/snippet}

{#snippet corps()}
  {#if note.warning}
    <p class="nv-alerte" role="note"><Icon name="alerte" size={20} /><span>{note.warning}</span></p>
  {/if}
  {#if une.length}
    <section class="nv-bloc" aria-label="À la une">
      <h4 class="v-eyebrow">À la une</h4>
      <div class="nv-une">
        {#each une as u, i (i)}
          <article class="nv-carte" class:nv-numerotee={majeure} style="--t: var(--av-{[1, 5, 3][i % 3]}); --t-encre: var(--av-{[1, 5, 3][i % 3]}-t)">
            {#if majeure}<span class="nv-num" aria-hidden="true">{String(i + 1).padStart(2, '0')}</span>{:else}<Icon name="etincelle" size={26} />{/if}
            <div class="nv-carte-c"><h5>{u.titre}</h5>{#if u.texte}<p>{u.texte}</p>{/if}</div>
          </article>
        {/each}
      </div>
    </section>
  {/if}
  {#if groupes.length}
    <section class="nv-bloc" aria-label="Par rubrique">
      {#if une.length}<h4 class="v-eyebrow">Tout le reste, par rubrique</h4>{/if}
      <div class="nv-tuiles">
        {#each groupes as g (g.sujet)}
          {@const t = teinte(g.sujet)}
          <section class="nv-tuile">
            <h5 class="nv-tuile-t"><span class="nv-ico" style="background: var(--av-{t}); color: var(--av-{t}-t)" aria-hidden="true"><Icon name={ICONES[g.sujet.toLowerCase()] ?? 'etincelle'} size={18} /></span>{g.sujet}</h5>
            <ul>
              {#each g.lignes as l, i (i)}<li><span class="nv-e nv-{l.rubrique}">{ETIQUETTES[l.rubrique]}</span>{l.texte}</li>{/each}
            </ul>
          </section>
        {/each}
      </div>
    </section>
  {/if}
{/snippet}

{#if vedette}
  <article class="nv nv-vedette" class:nouvelle data-note>
    <header class="nv-hero" class:nv-majeure={majeure}>
      <div class="nv-sur">
        <span class="v-eyebrow">{entete}</span>
        {#if majeure}<span class="nv-neuf">Version majeure</span>{:else if nouvelle}<span class="nv-neuf">Nouveau</span>{/if}
      </div>
      {#if majeure && note.big_number}<p class="nv-chiffre" aria-hidden="true">{note.big_number}</p>{/if}
      <h3 class="nv-titre">{titreNote(note)}</h3>
      {#if note.intro}<p class="nv-intro">{note.intro}</p>{/if}
      {#if majeure}<img class="nv-illu" src={imageIllustration(note.illustration ?? '')} alt="" />{:else}{@render compteurs()}{/if}
    </header>
    {@render corps()}
  </article>
{:else}
  <details class="nv nv-pliee" class:nouvelle open={nouvelle} data-note>
    <summary class="nv-resume">
      <b class="nv-resume-v">{note.version || titreNote(note)}</b>
      <span class="nv-resume-t">{resumeNote(note)}</span>
      <span class="nv-resume-d v-mono">{date}</span>
      <span class="nv-chevron" aria-hidden="true"><Icon name="bas" size={16} /></span>
    </summary>
    <div class="nv-plie">
      {#if note.title && note.version}<h3 class="nv-titre-p">{note.title}</h3>{/if}
      {#if note.intro && note.title && note.version}<p class="nv-intro">{note.intro}</p>{/if}
      {@render corps()}
    </div>
  </details>
{/if}

<style>
  .nv { display: flex; flex-direction: column; gap: 14px; min-width: 0; container-type: inline-size; }
  .nv-new { --e: var(--rose-texte); --e-fond: var(--rose-doux); }
  .nv-improvements { --e: var(--info); --e-fond: var(--info-fond); }
  .nv-fixes { --e: var(--ok); --e-fond: var(--ok-fond); }

  .nv-hero { display: flex; flex-direction: column; gap: 10px; padding: 28px; border-radius: var(--r-xl); background: var(--dock-fond); color: var(--dock-texte); box-shadow: 0 0 0 1px var(--dock-trait); }
  .nouvelle .nv-hero { box-shadow: 0 0 0 1px var(--dock-trait), 0 0 0 4px var(--rose); }
  .nv-majeure { --dock-fond: #2b2740; --dock-texte: #fbf3ea; --dock-trait: #3a3550; padding-bottom: 0; overflow: hidden; }
  .nv-majeure .nv-neuf { background: #f6c6d6; color: #2b2740; }
  .nv-chiffre { margin: 6px 0 0; font-family: var(--f-titre); font-size: clamp(96px, 34cqi, 176px); line-height: 0.82; font-weight: 800; letter-spacing: -0.06em; color: #f6c6d6; overflow-wrap: anywhere; }
  .nv-illu { display: block; width: calc(100% + 56px); max-width: none; height: auto; margin: 4px -28px 0; }
  .nv-numerotee { flex-direction: row; align-items: flex-start; gap: 16px; }
  .nv-carte-c { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .nv-une:has(.nv-numerotee) { grid-template-columns: minmax(0, 1fr); }
  .nv-num { flex: none; font-family: var(--f-titre); font-size: 40px; font-weight: 800; line-height: 1; }
  .nv-sur { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .nv-hero .v-eyebrow { color: color-mix(in srgb, var(--dock-texte) 72%, transparent); }
  .nv-neuf { display: inline-flex; align-items: center; height: 20px; padding: 0 9px; border-radius: var(--r-p); background: var(--rose); color: var(--encre); font-size: var(--t-min); font-weight: 700; white-space: nowrap; }
  .nv-titre { margin: 0; font-family: var(--f-titre); font-size: clamp(28px, 6cqi, 40px); line-height: 1.05; font-weight: 800; letter-spacing: -0.035em; overflow-wrap: anywhere; }
  .nv-intro { margin: 0; max-width: 60ch; font-size: 15px; line-height: 1.55; white-space: pre-line; overflow-wrap: anywhere; }
  .nv-hero .nv-intro { color: color-mix(in srgb, var(--dock-texte) 86%, transparent); }
  .nv-compteurs { list-style: none; margin: 2px 0 0; padding: 0; display: flex; gap: 6px; flex-wrap: wrap; }
  .nv-c { display: inline-flex; align-items: center; gap: 5px; height: 24px; padding: 0 10px; border-radius: var(--r-p); background: var(--e-fond); color: var(--e); font-size: 12px; white-space: nowrap; }
  .nv-c b { font-weight: 700; font-variant-numeric: tabular-nums; }

  .nv-alerte { display: flex; align-items: center; gap: 12px; margin: 0; padding: 14px 16px; border-radius: var(--r); background: var(--attention-fond); color: var(--attention); font-size: 14px; line-height: 1.45; overflow-wrap: anywhere; }
  .nv-alerte :global(.icon) { flex: none; }

  .nv-bloc { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .nv-bloc h4 { margin: 6px 4px 0; font-weight: 400; }
  .nv-une { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 15rem), 1fr)); gap: 12px; }
  .nv-carte { display: flex; flex-direction: column; gap: 8px; padding: 20px; border-radius: var(--r-l); background: var(--t); color: var(--t-encre); min-width: 0; }
  .nv-carte h5 { margin: 0; font-family: var(--f-titre); font-size: 19px; font-weight: 700; letter-spacing: -0.02em; line-height: 1.2; overflow-wrap: anywhere; }
  .nv-carte p { margin: 0; font-size: 14px; line-height: 1.5; overflow-wrap: anywhere; }

  .nv-tuiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 17rem), 1fr)); gap: 12px; align-items: start; }
  .nv-tuile { display: flex; flex-direction: column; gap: 12px; padding: 18px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); min-width: 0; }
  .nv-tuile-t { display: flex; align-items: center; gap: 10px; margin: 0; font-family: var(--f-titre); font-size: 17px; font-weight: 700; overflow-wrap: anywhere; }
  .nv-ico { display: grid; place-items: center; width: 36px; height: 36px; border-radius: var(--r-s); flex: none; }
  .nv-tuile ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .nv-tuile li { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; padding: 10px 0; border-top: 1px solid var(--trait); font-size: 14px; line-height: 1.45; overflow-wrap: anywhere; }
  .nv-tuile li:last-child { padding-bottom: 0; }
  .nv-e { padding: 2px 7px; border-radius: var(--r-xs); background: var(--e-fond); color: var(--e); font-size: var(--t-min); font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; }

  .nv-pliee { gap: 0; border-radius: var(--r); background: var(--surface); box-shadow: var(--o1); }
  .nv-pliee.nouvelle { box-shadow: inset 0 0 0 1.5px var(--rose), var(--o1); }
  .nv-resume { display: grid; grid-template-columns: auto minmax(0, 1fr) auto auto; align-items: center; gap: 12px; padding: 12px 16px; min-height: 44px; box-sizing: border-box; cursor: pointer; list-style: none; border-radius: inherit; }
  .nv-resume::-webkit-details-marker { display: none; }
  .nv-resume:hover { background: var(--surface-2); }
  .nv-resume:focus-visible { outline: var(--focus); outline-offset: -2px; }
  .nv-resume-v { font-family: var(--f-titre); font-size: 16px; }
  .nv-resume-t { overflow: hidden; color: var(--encre-2); font-size: 14px; white-space: nowrap; text-overflow: ellipsis; }
  .nv-resume-d { color: var(--gris); font-size: 12px; white-space: nowrap; }
  .nv-chevron { display: grid; place-items: center; transition: transform var(--d, 0.2s) ease; color: var(--gris); }
  .nv-pliee[open] .nv-chevron { transform: rotate(180deg); }
  .nv-plie { display: flex; flex-direction: column; gap: 14px; padding: 16px; border-top: 1px solid var(--trait); background: var(--papier); border-radius: 0 0 var(--r) var(--r); }
  .nv-titre-p { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }

  @container (max-width: 480px) {
    .nv-hero { padding: 20px; border-radius: var(--r-l); }
    .nv-majeure { padding-bottom: 0; }
    .nv-illu { width: calc(100% + 40px); margin: 4px -20px 0; }
    .nv-resume { grid-template-columns: auto minmax(0, 1fr) auto; }
    .nv-resume-d { display: none; }
  }
</style>
