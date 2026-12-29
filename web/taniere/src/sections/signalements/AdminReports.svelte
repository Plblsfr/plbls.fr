<script lang="ts">
  import { Icon, EtatVide, Etiquette, Attente } from '@plbls/ui-svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { untrack } from 'svelte'
  import { api } from '../../lib/api'
  import { REPORT_CATEGORIES, REPORT_PLATFORMS, REPORT_STATUS, label } from '$plbls/sections/signalements/libelles'
  import FicheSignalement from './FicheSignalement.svelte'
  import { SERVICES } from '../../lib/atraiter.svelte'
  import { router } from '../../lib/route.svelte'
  import { Lecture } from '$plbls/lib/lecture.svelte'
  import { messageOf } from '$plbls/lib/ui'
  import type { Report, ReportStatus } from '$plbls/lib/types'

  let { fail }: { fail: (e: unknown) => void } = $props()

  const when = (d: string) => new Date(d).toLocaleDateString('fr-FR')
  const TONE: Record<ReportStatus, string> = { new: 'info', in_progress: 'att', resolved: 'ok', rejected: 'dgr', duplicate: '' }
  const FILTRES = { status: 'statut', category: 'categorie', platform: 'plateforme', service: 'service', q: 'q' } as const
  const filters = $derived(Object.fromEntries(Object.entries(FILTRES).map(([k, cle]) => [k, router.parametre(cle)])) as Record<keyof typeof FILTRES, string>)
  const filtrer = (k: keyof typeof FILTRES) => (v: string) => router.regler({ [FILTRES[k]]: v })
  const lecture = new Lecture(() => api.signalements(filters), 'Impossible de lire les signalements pour le moment.')
  let q = $state(router.parametre('q'))
  const list = $derived(lecture.data ?? [])
  let open = $state.raw<Report | null>(null)
  let panne = $state('')

  const load = lecture.lire
  $effect(() => { void lecture.recommencer() })

  const choisi = $derived(router.parametre('signalement'))
  async function show(id: string) {
    panne = ''
    try {
      const r = await api.signalement(id)
      if (id !== choisi) return
      open = r
      void load()
    } catch (e) { panne = messageOf(e, 'Impossible de lire ce signalement.') }
  }
  $effect(() => {
    const id = choisi
    untrack(() => { open = null; if (id) void show(id) })
  })
  const close = () => router.fermerFiche('signalement')

  completerEntete(() => ({ recherche: { label: 'Rechercher un signalement', placeholder: 'Titre, texte ou auteur', valeur: q, delai: 300, oninput: (v) => (q = v), onrecherche: filtrer('q') } }))
</script>

<section class="v-card rp-card">
  <div class="rp-filtres">
    <select class="plbls-select" aria-label="Service" bind:value={() => filters.service, filtrer('service')}><option value="">Service</option>{#each Object.entries(SERVICES) as [id, nom] (id)}<option value={id}>{nom}</option>{/each}</select>
    <select class="plbls-select" aria-label="Statut" bind:value={() => filters.status, filtrer('status')}><option value="">Statut</option>{#each Object.entries(REPORT_STATUS) as [id, l] (id)}<option value={id}>{l}</option>{/each}</select>
    <select class="plbls-select" aria-label="Sujet" bind:value={() => filters.category, filtrer('category')}><option value="">Sujet</option>{#each REPORT_CATEGORIES.slice(1) as c (c.id)}<option value={c.id}>{c.label}</option>{/each}</select>
    <select class="plbls-select" aria-label="Appareil" bind:value={() => filters.platform, filtrer('platform')}><option value="">Appareil</option>{#each REPORT_PLATFORMS as p (p.id)}<option value={p.id}>{p.label}</option>{/each}</select>
  </div>

  <div class="rp-panes" class:detail={!!choisi}>
    <ul class="rp-list">
      {#each list as r (r.id)}
        <li>
          <button class="rp-row" aria-current={choisi === r.id ? 'true' : undefined} onclick={() => router.ouvrirFiche('signalement', r.id)}>
            <span class="rp-row-t">
              <b class="v-ell">{r.title}</b>
              <span class="rp-meta">{r.author} · {when(r.created_at)} · {SERVICES[r.service] ?? r.service}{r.category ? ` · ${label(REPORT_CATEGORIES, r.category)}` : ''}</span>
            </span>
            <span class="rp-tags">
              <Etiquette>{label(REPORT_PLATFORMS, r.platform)}</Etiquette>
              {#if !r.seen}<Etiquette ton="rose">non lu</Etiquette>{/if}
              <span class="v-tag {TONE[r.status]}">{REPORT_STATUS[r.status]}</span>
            </span>
          </button>
        </li>
      {:else}<li class="rp-vide">{#if lecture.data}<p class="v-note">{Object.values(filters).some(Boolean) ? 'Aucun signalement ne correspond' : 'Aucun signalement'}</p>{:else}<Attente texte="Lecture des signalements…" erreur={lecture.erreur} reessayer={load} />{/if}</li>{/each}
    </ul>

    <div class="rp-detail">
      {#if choisi}
        <button class="plbls-button plbls-button--compact plbls-button--discret rp-back" onclick={close}><Icon name="gauche" size={16} />Liste</button>
        {#if open && open.id === choisi}
          {#key open.id}<FicheSignalement signalement={open} autres={list} {fail} onchange={load} onsupprime={() => { close(); void load() }} />{/key}
        {:else}<Attente texte="Lecture du signalement…" erreur={panne} reessayer={() => show(choisi)} />{/if}
      {:else}
        <EtatVide icone="drapeau" class="rp-empty">Choisis un signalement pour le traiter.</EtatVide>
      {/if}
    </div>
  </div>
</section>

<style>
  .rp-card { display: flex; flex-direction: column; padding: 0; overflow: clip; }
  .rp-filtres { display: flex; flex-wrap: wrap; gap: 8px; max-width: 720px; padding: 16px 20px; }
  .rp-filtres .plbls-select { flex: 1 1 9rem; min-width: 0; height: 36px; min-height: max(36px, var(--cible)); }
  .rp-panes { display: grid; grid-template-columns: minmax(260px, 340px) minmax(0, 1fr); min-height: 420px; border-top: 1px solid var(--trait); }
  .rp-list { list-style: none; margin: 0; padding: 0; border-right: 1px solid var(--trait); max-height: 70vh; overflow-y: auto; }
  .rp-row { display: flex; flex-direction: column; align-items: stretch; gap: 6px; width: 100%; padding: 12px 14px; border: 0; border-bottom: 1px solid var(--trait); background: transparent; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .rp-row:hover { background: var(--papier-2); }
  .rp-row[aria-current='true'] { --gris: var(--encre); background: var(--rose-doux); }
  .rp-row:focus-visible { outline: none; box-shadow: inset var(--anneau); }
  .rp-row-t { display: flex; flex-direction: column; gap: 2px; min-width: 0; font-size: 14px; }
  .rp-meta { color: var(--gris); }
  .rp-tags { display: flex; flex-wrap: wrap; gap: 4px; }
  .rp-vide { padding: 16px; }
  .rp-detail { display: flex; flex-direction: column; gap: 14px; padding: 18px 22px; min-width: 0; }
  .rp-back { display: none; align-self: flex-start; }
  :global(.v-empty.rp-empty) { margin: auto 0; }
  @container adm (max-width: 752px) {
    .rp-panes { grid-template-columns: minmax(0, 1fr); }
    .rp-list { border-right: 0; max-height: none; }
    .rp-panes.detail .rp-list, .rp-panes:not(.detail) .rp-detail { display: none; }
    .rp-back { display: inline-flex; }
  }
  @media (max-width: 720px) { .rp-detail { padding: 14px 16px; } .rp-filtres { padding: 12px 16px; } }
</style>
