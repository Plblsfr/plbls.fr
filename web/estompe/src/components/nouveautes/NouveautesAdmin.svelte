<script lang="ts">
  import Icon from '../Icon.svelte'
  import NoteVersion from './NoteVersion.svelte'
  import { api } from '../../lib/api'
  import { confirmer } from '../../lib/confirm.svelte'
  import { RUBRIQUES, dateNote, lignes, titreNote } from '../../lib/nouveautes.svelte'
  import type { ChangelogEntry, ChangelogInput } from '../../lib/types'

  let { fail }: { fail: (e: unknown) => void } = $props()

  type Formulaire = { version: string; title: string; intro: string; warning: string; highlights: string; new: string; improvements: string; fixes: string }
  const vide = (): Formulaire => ({ version: __APP_VERSION__, title: '', intro: '', warning: '', highlights: '', new: '', improvements: '', fixes: '' })

  let notes = $state<ChangelogEntry[]>([])
  let chargees = $state(false)
  let edition = $state<{ id: string | null; publiee: string | null } | null>(null)
  let form = $state<Formulaire>(vide())
  let busy = $state(false)
  let info = $state('')

  const saisie = (published: boolean): ChangelogInput => ({
    version: form.version.trim(), title: form.title.trim(), intro: form.intro.trim(), warning: form.warning.trim(), highlights: lignes(form.highlights),
    new: lignes(form.new), improvements: lignes(form.improvements), fixes: lignes(form.fixes), published,
  })
  const apercu = $derived({ ...saisie(false), published_at: edition?.publiee ?? null })
  const complete = $derived(!!(apercu.version || apercu.title) && !!(apercu.intro || apercu.highlights.length || apercu.new.length || apercu.improvements.length || apercu.fixes.length))

  const charger = () => api.adminChangelog().then((l) => { notes = l; chargees = true }).catch(fail)
  void charger()

  function ouvrir(n?: ChangelogEntry) {
    info = ''
    edition = { id: n?.id ?? null, publiee: n?.published_at ?? null }
    form = n
      ? { version: n.version, title: n.title, intro: n.intro, warning: n.warning, highlights: n.highlights.join('\n'), new: n.new.join('\n'), improvements: n.improvements.join('\n'), fixes: n.fixes.join('\n') }
      : vide()
  }

  async function enregistrer(published: boolean) {
    if (!edition || busy) return
    if (published && !edition.publiee && !(await confirmer({ titre: 'Publier la note', message: `Publier « ${titreNote(apercu)} » ? Elle s'affichera aussitôt chez tous les utilisateurs.`, action: 'Publier' }))) return
    busy = true
    const avant = edition.publiee
    try {
      const corps = saisie(published)
      const n = edition.id ? await api.updateChangelog(edition.id, corps) : await api.createChangelog(corps)
      edition = { id: n.id, publiee: n.published_at }
      info = n.published_at ? (avant ? 'Note enregistrée' : 'Note publiée') : 'Brouillon enregistré'
      await charger()
    } catch (e) { fail(e) } finally { busy = false }
  }

  async function supprimer() {
    if (!edition?.id || busy) return
    if (!(await confirmer({ titre: 'Supprimer la note', message: `Supprimer définitivement « ${titreNote(apercu)} » ?${edition.publiee ? ' Elle disparaîtra chez tous les utilisateurs.' : ''}`, action: 'Supprimer', destructif: true }))) return
    busy = true
    try {
      await api.deleteChangelog(edition.id)
      edition = null
      await charger()
    } catch (e) { fail(e) } finally { busy = false }
  }
</script>

{#if edition}
  <div class="nva-ed">
    <section class="v-card adm-card nva-form">
      <div class="nva-h">
        <button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => (edition = null)}>‹ Toutes les notes</button>
        <span class="v-tag" class:ok={!!edition.publiee}>{edition.publiee ? `publiée le ${dateNote(edition.publiee)}` : 'brouillon'}</span>
      </div>
      {#if info}<div class="v-alert ok" role="status"><Icon name="ok" size={18} /><span>{info}</span></div>{/if}
      <form class="nva-champs" onsubmit={(e) => { e.preventDefault(); void enregistrer(!!edition?.publiee) }}>
        <div class="nva-ligne">
          <div class="plbls-field"><label class="plbls-field__label" for="nva-version">Version</label><input id="nva-version" class="plbls-input v-mono" bind:value={form.version} maxlength="32" placeholder="0.160.0" /></div>
          <div class="plbls-field grow"><label class="plbls-field__label" for="nva-titre">Titre (facultatif)</label><input id="nva-titre" class="plbls-input" bind:value={form.title} maxlength="120" placeholder="Estompe {form.version || '…'}" /></div>
        </div>
        <div class="plbls-field"><label class="plbls-field__label" for="nva-intro">Introduction (facultative)</label><textarea id="nva-intro" class="plbls-input plbls-textarea" rows="3" bind:value={form.intro} maxlength="1000"></textarea></div>
        <div class="plbls-field"><label class="plbls-field__label" for="nva-avert">Avertissement (facultatif)</label><input id="nva-avert" class="plbls-input" bind:value={form.warning} maxlength="300" placeholder="Les voyages déjà créés ne sont plus disponibles." /></div>
        <div class="plbls-field"><label class="plbls-field__label" for="nva-une">À la une <span class="v-note">· 3 au plus, « Titre : description »</span></label><textarea id="nva-une" class="plbls-input plbls-textarea" rows="3" bind:value={form.highlights}></textarea></div>
        {#each RUBRIQUES as r (r.cle)}
          <div class="plbls-field"><label class="plbls-field__label" for="nva-{r.cle}">{r.titre} <span class="v-note">· une ligne par élément</span></label><textarea id="nva-{r.cle}" class="plbls-input plbls-textarea" rows="4" bind:value={form[r.cle]}></textarea></div>
        {/each}
        <p class="v-note">Commencez une ligne par « Entracte : », « Voyages : »… pour la ranger dans la tuile de ce sujet ; sans sujet, elle va dans « Général ». Texte court, en français simple, orienté bénéfice pour l'utilisateur. Une version ou un titre, et au moins une ligne ou une introduction.</p>
        <div class="nva-actions">
          {#if edition.id}<button type="button" class="plbls-button plbls-button--compact plbls-button--discret adm-dgr" disabled={busy} onclick={supprimer}>Supprimer</button>{/if}
          <span class="grow"></span>
          {#if edition.publiee}
            <button type="button" class="plbls-button plbls-button--contour" disabled={busy || !complete} onclick={() => enregistrer(false)}>Repasser en brouillon</button>
            <button class="plbls-button" disabled={busy || !complete}>Enregistrer</button>
          {:else}
            <button type="button" class="plbls-button plbls-button--contour" disabled={busy || !complete} onclick={() => enregistrer(false)}>Enregistrer le brouillon</button>
            <button type="button" class="plbls-button" disabled={busy || !complete} onclick={() => enregistrer(true)}><Icon name="etincelle" size={16} />Publier</button>
          {/if}
        </div>
      </form>
    </section>
    <section class="nva-apercu" aria-label="Aperçu">
      <h3 class="v-eyebrow">Aperçu</h3>
      <NoteVersion note={apercu} />
    </section>
  </div>
{:else}
  <section class="v-card adm-card">
    <div class="nva-h">
      <h2 class="adm-t grow">Notes de version</h2>
      <button class="plbls-button plbls-button--compact" onclick={() => ouvrir()}><Icon name="plus" size={16} />Nouvelle note</button>
    </div>
    <p class="v-note">Publiées, elles apparaissent dans Paramètres › Nouveautés, avec une pastille et un encart chez chaque utilisateur jusqu'à ce qu'il les lise. Un brouillon n'est visible qu'ici.</p>
    <ul class="nva-liste">
      {#each notes as n (n.id)}
        <li>
          <button class="nva-item" onclick={() => ouvrir(n)}>
            <span class="nva-item-t"><b>{titreNote(n)}</b>{#if n.title && n.version}<span class="v-mono v-mute">v{n.version}</span>{/if}</span>
            <span class="v-note">{RUBRIQUES.map((r) => n[r.cle].length && `${n[r.cle].length} ${r.titre.toLowerCase()}`).filter(Boolean).join(' · ') || 'introduction seule'}</span>
            <span class="v-tag" class:ok={!!n.published_at}>{n.published_at ? dateNote(n.published_at) : 'brouillon'}</span>
          </button>
        </li>
      {:else}<li class="v-note">{chargees ? 'Aucune note' : 'Chargement…'}</li>{/each}
    </ul>
  </section>
{/if}

<style>
  .adm-card { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .adm-t { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }
  .adm-dgr { color: var(--danger); }
  .nva-h { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .nva-ed { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 20px; align-items: start; }
  .nva-champs { display: flex; flex-direction: column; gap: 12px; }
  .nva-ligne { display: flex; gap: 10px; flex-wrap: wrap; }
  .nva-ligne .plbls-field:first-child { width: 9rem; }
  .nva-champs textarea { resize: vertical; }
  .nva-champs p { margin: 0; }
  .nva-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .nva-apercu { position: sticky; top: 0; display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .nva-apercu h3 { margin: 0; font-weight: 400; }
  .nva-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .nva-item { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 2px 10px; width: 100%; padding: 10px 4px; border: 0; border-bottom: 1px solid var(--trait); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .nva-liste li:last-child .nva-item { border-bottom: 0; }
  .nva-item:hover { background: var(--papier); }
  .nva-item-t { display: flex; align-items: baseline; gap: 8px; min-width: 0; overflow-wrap: anywhere; }
  .nva-item .v-note { grid-column: 1; }
  .nva-item .v-tag { grid-column: 2; grid-row: 1 / span 2; }
  @media (max-width: 960px) { .nva-ed { grid-template-columns: minmax(0, 1fr); } .nva-apercu { position: static; } }
</style>
