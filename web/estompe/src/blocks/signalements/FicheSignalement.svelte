<script lang="ts">
  import { Alerte, BarreActions, Bouton, confirmer, Icon, Interrupteur, Segments } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import BrouillonRepris from '../../components/BrouillonRepris.svelte'
  import { api } from '../../lib/api'
  import { aTraiter } from '../../lib/atraiter.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { Saisie } from '../../lib/saisies.svelte'
  import { app } from '../../lib/store.svelte'
  import { telecharger } from '../../lib/telechargements.svelte'
  import { notify } from '../../lib/ui'
  import type { Report, ReportStatus } from '../../lib/types'
  import { annonceDe, formatReport, label, REPORT_CATEGORIES, REPORT_PLATFORMS, REPORT_STATUS } from './report'

  let { signalement, autres, fail, onchange, onsupprime }: { signalement: Report; autres: Report[]; fail: (e: unknown) => void; onchange: () => void; onsupprime: () => void } = $props()

  const depart = untrack(() => signalement)
  let open = $state.raw<Report>(depart)
  let status = $state<ReportStatus>(depart.status)
  let duplicateOf = $state(depart.duplicate_of ?? '')
  const notes = new Saisie(`signalement-notes:${depart.id}`, depart.notes ?? '')
  const reponse = new Saisie(`signalement-reponse:${depart.id}`, '')
  $effect(() => notes.garder())
  $effect(() => reponse.garder())

  const nom = $derived(app.nomDe(open.author_id ?? '', open.author ?? 'la personne'))
  const repondable = $derived(app.phase !== 'admin' && !!open.author && open.author_id !== app.meId)
  const change = $derived(status !== open.status)
  let prevenir = $state(false)
  let message = $state('')
  const choisirStatut = (v: ReportStatus) => { prevenir = v === 'resolved'; message = annonceDe(v, open.title, open.category) }

  let shots = $state<{ id: string; url: string }[]>([])
  $effect(() => {
    let parti = false
    const lues: string[] = []
    for (const a of depart.attachments ?? []) if (!a.expired) api.fileBlobUrl(a.id).then((url) => { if (parti) return URL.revokeObjectURL(url); lues.push(url); shots.push({ id: a.id, url }) }).catch(() => {})
    return () => { parti = true; lues.forEach((u) => URL.revokeObjectURL(u)) }
  })

  let envoi = $state(false)
  let conversation = $state('')
  let prevenu = $state('')

  async function repondre(e: SubmitEvent) {
    e.preventDefault()
    const texte = reponse.valeur.trim()
    if (!texte || envoi) return
    envoi = true
    try {
      const dm = await api.openDM(open.author!)
      await api.sendDMMessage(dm.id, texte)
      conversation = dm.id
      reponse.valeur = ''
      reponse.enregistree()
      prevenu = `Ta réponse est partie à ${nom}.`
      open = await api.updateReport(open.id, { status: open.status, duplicate_of: open.duplicate_of ?? undefined, notes: open.notes ?? '', reply: texte })
    } catch (err) {
      if (conversation) notify.error(err, 'La réponse est partie, mais elle n’a pas été notée dans le signalement.')
      else notify.error(err, 'La réponse n’est pas partie. Elle est gardée, réessaie.')
    } finally { envoi = false }
  }

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault()
    const annonce = change ? (prevenir ? message.trim() : '') : undefined
    try {
      const r = await api.updateReport(open.id, { status, duplicate_of: status === 'duplicate' ? duplicateOf : undefined, notes: notes.valeur, message: annonce })
      open = r
      notes.valeur = r.notes ?? ''
      notes.enregistree()
      conversation = ''
      prevenu = annonce && r.notified !== false ? `${nom} a reçu ton message.` : ''
      if (r.notified === false) notify.fail(`Le signalement est mis à jour, mais le message à ${nom} n’est pas parti.`)
      else notify.ok('Signalement mis à jour.')
      onchange()
      void aTraiter.relire()
    } catch (err) { fail(err) }
  }

  async function supprimer() {
    if (!(await confirmer({ titre: 'Supprimer le signalement', message: `Supprimer définitivement le signalement « ${open.title} » ?`, action: 'Supprimer le signalement', destructif: true }))) return
    try {
      await api.deleteReport(open.id)
      notes.abandonner()
      reponse.abandonner()
      onsupprime()
      void aTraiter.relire()
    } catch (err) { fail(err) }
  }

  const quand = (d: string) => new Date(d).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })
  const copier = () => navigator.clipboard.writeText(formatReport(open)).then(() => notify.info('Signalement copié.'), () => notify.info('Copie impossible.'))
  const telechargerJournal = () => void telecharger({ blob: new Blob([open.logs ?? ''], { type: 'text/plain' }), nom: `signalement-${open.id}.log` })
</script>

<div class="rp-head">
  <h3 class="v-titre">{open.title}</h3>
  <p class="v-note">{#if open.author_sub && app.adminSections.some((s) => s.id === 'acces')}<a href={hrefs.admin('acces', '', `compte=${encodeURIComponent(open.author_sub)}`)} title="Voir ses droits">{nom}</a>{:else}{nom}{/if} · {quand(open.created_at)} · {label(REPORT_CATEGORIES, open.category)} · {label(REPORT_PLATFORMS, open.platform)}</p>
</div>
<p class="desc">{open.description}</p>
{#if shots.length}
  <div class="rp-shots">{#each shots as s (s.id)}<a href={s.url} target="_blank" rel="noopener"><img class="shot" src={s.url} alt="Capture jointe" /></a>{/each}</div>
{/if}

{#if open.replies?.length}
  <ul class="rp-reponses" aria-label="Réponses envoyées">
    {#each open.replies as r (r.at)}<li><p>{r.text}</p><span class="v-note">Envoyée le {quand(r.at)}</span></li>{/each}
  </ul>
{/if}
{#if prevenu}
  <Alerte ton="ok">{prevenu}{#snippet action()}{#if conversation}<a class="rp-lien" href={hrefs.dm(conversation)}>Voir la conversation</a>{/if}{/snippet}</Alerte>
{/if}
{#if repondable}
  <form class="rp-form" onsubmit={repondre}>
    {#if reponse.repris}<BrouillonRepris onabandonner={() => reponse.abandonner()} />{/if}
    <div class="plbls-field">
      <label class="plbls-field__label" for="rp-reponse">Répondre à {nom}</label>
      <textarea id="rp-reponse" class="plbls-input plbls-textarea" rows="3" bind:value={reponse.valeur} maxlength="4000" placeholder="En message privé, en ton nom"></textarea>
    </div>
    <div class="rp-f"><Bouton type="submit" variante="contour" occupe={envoi} disabled={!reponse.valeur.trim()}><Icon name="envoi" size={16} />Envoyer la réponse</Bouton></div>
  </form>
{/if}

<form id="rp-traitement" class="rp-form" onsubmit={enregistrer}>
  <h4 class="v-eyebrow">Traitement</h4>
  <Segments class="rp-seg" label="Statut" bind:valeur={status} onchange={choisirStatut} options={(Object.keys(REPORT_STATUS) as ReportStatus[]).map((id) => ({ valeur: id, label: REPORT_STATUS[id] }))} />
  {#if status === 'duplicate'}
    <div class="rp-dup">
      <select class="plbls-select" aria-label="Signalement d'origine" bind:value={duplicateOf} required>
        <option value="">Signalement d'origine…</option>
        {#each autres.filter((r) => r.id !== open.id) as r (r.id)}<option value={r.id}>{r.title} ({r.author})</option>{/each}
      </select>
      {#if open.duplicate_of}<Bouton variante="contour" compact onclick={() => router.ouvrirFiche('signalement', open.duplicate_of!)}>Voir l’original</Bouton>{/if}
    </div>
  {/if}
  {#if change}
    <Interrupteur bind:checked={prevenir}>Prévenir {nom}</Interrupteur>
    {#if prevenir}
      <div class="plbls-field">
        <label class="plbls-field__label" for="rp-annonce">{nom} recevra ce message</label>
        <textarea id="rp-annonce" class="plbls-input plbls-textarea" rows="3" bind:value={message} maxlength="4000" required></textarea>
      </div>
    {:else}
      <p class="v-note">Aucun message ne partira.</p>
    {/if}
  {/if}
  {#if notes.repris}<BrouillonRepris onabandonner={() => notes.abandonner()} />{/if}
  <div class="plbls-field">
    <label class="plbls-field__label" for="rp-notes">Notes internes</label>
    <textarea id="rp-notes" class="plbls-input plbls-textarea" rows="3" placeholder="Visibles des administrateurs seulement" bind:value={notes.valeur} maxlength="4000"></textarea>
  </div>
</form>

{#if Object.keys(open.tech ?? {}).length}
  <details class="rp-det">
    <summary class="v-lbl">Informations techniques</summary>
    <ul class="rp-kv">{#each Object.entries(open.tech ?? {}) as [k, v]}<li><span>{k}</span><span class="v-mono">{v}</span></li>{/each}</ul>
  </details>
{/if}
{#if open.logs}
  <details class="rp-det">
    <summary class="v-lbl">{open.category === 'interface' ? 'Détail pour refaire l’écran' : 'Journal technique'}</summary>
    <pre class="logs">{open.logs}</pre>
    <Bouton variante="contour" compact onclick={telechargerJournal}><Icon name="telecharge" size={16} />{open.category === 'interface' ? 'Télécharger le détail' : 'Télécharger le journal'}</Bouton>
  </details>
{/if}

<BarreActions active={false}>
  <button type="button" class="plbls-button plbls-button--discret rp-dgr" onclick={supprimer}>Supprimer</button>
  <Bouton variante="contour" onclick={copier}><Icon name="copie" size={16} />Copier</Bouton>
  <Bouton type="submit" form="rp-traitement">Enregistrer</Bouton>
</BarreActions>

<style>
  p a { display: inline-block; min-height: var(--cible); align-content: center; }
  .rp-head { display: flex; flex-direction: column; gap: 4px; }
  .rp-head h3 { margin: 0; font-size: 22px; overflow-wrap: anywhere; }
  .rp-head p { margin: 0; }
  .desc { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 14px; }
  .rp-shots { display: flex; flex-wrap: wrap; gap: 8px; }
  .shot { display: block; max-width: 100%; max-height: 18rem; border-radius: var(--r-s); box-shadow: var(--o1); }
  .rp-reponses { display: flex; flex-direction: column; gap: 8px; margin: 0; padding: 0; list-style: none; }
  .rp-reponses li { display: flex; flex-direction: column; gap: 4px; padding: 10px 14px; border-radius: var(--r); background: var(--papier-2); }
  .rp-reponses p { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 14px; }
  .rp-lien { display: inline-flex; align-items: center; min-height: max(24px, var(--cible)); color: var(--encre); font-weight: 600; }
  .rp-det { display: flex; flex-direction: column; gap: 8px; }
  .rp-det > summary { display: list-item; min-height: max(24px, var(--cible)); align-content: center; cursor: pointer; }
  .rp-det > summary:focus-visible { outline: none; box-shadow: var(--anneau); border-radius: var(--r-xs); }
  .rp-kv { list-style: none; margin: 0; padding: 0; }
  .rp-kv li { display: flex; gap: 10px; padding: 6px 0; border-bottom: 1px solid var(--trait); font-size: 14px; overflow-wrap: anywhere; }
  .rp-kv li > span:first-child { flex: 0 0 110px; color: var(--gris); }
  .rp-kv li > span:last-child { min-width: 0; font-size: 14px; }
  .logs { margin: 0 0 8px; max-height: 16rem; overflow: auto; padding: 12px; border-radius: var(--r); background: var(--papier-2); color: var(--encre); font-family: var(--f-mono); font-size: var(--t-min); line-height: 1.5; white-space: pre-wrap; word-break: break-word; }
  .rp-form { display: flex; flex-direction: column; gap: 12px; padding-top: 14px; border-top: 1px solid var(--trait); }
  .rp-form h4 { margin: 0; font-weight: 400; }
  :global(.rp-seg) { flex-wrap: wrap; align-self: flex-start; border-radius: var(--r); }
  .rp-dup { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .rp-dup .plbls-select { flex: 1 1 220px; width: auto; min-width: 0; }
  textarea { resize: vertical; }
  .rp-f { display: flex; justify-content: flex-end; gap: 8px; flex-wrap: wrap; }
  .rp-dgr { color: var(--danger); margin-right: auto; }
</style>
