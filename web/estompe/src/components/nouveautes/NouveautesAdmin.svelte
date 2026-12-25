<script lang="ts">
  import { Attente, EtatVide, Icon, Bouton } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import EditeurNote from './EditeurNote.svelte'
  import { api } from '../../lib/api'
  import { router } from '../../lib/route.svelte'
  import { RUBRIQUES, dateNote, decouperLigne, titreNote } from '../../lib/nouveautes.svelte'
  import { Lecture } from '../../lib/lecture.svelte'
  import type { ChangelogEntry } from '../../lib/types'

  let { fail }: { fail: (e: unknown) => void } = $props()

  const SUJETS = ['Général', 'Messagerie', 'Vocal', 'Entracte', 'Voyages', 'Profil']

  const lecture = new Lecture(() => api.adminChangelog(), 'Impossible de lire les notes pour le moment.')
  const notes = $derived(lecture.data ?? [])
  let edition = $state<{ note: ChangelogEntry | null } | null>(null)
  const ouverte = $derived(router.parametre('note'))
  const chargees = $derived(!!lecture.data)

  const sujets = $derived([...new Set([...SUJETS, ...notes.flatMap((n) => RUBRIQUES.flatMap(({ cle }) => n[cle].map((l) => decouperLigne(l).sujet))).filter(Boolean)])])

  const charger = lecture.lire
  void charger()
  $effect(() => {
    const id = ouverte
    const note = chargees ? untrack(() => notes.find((n) => n.id === id)) : undefined
    edition = id === 'nouvelle' ? { note: null } : note ? { note } : null
  })
</script>

{#if edition}
  {#key edition}
    <EditeurNote note={edition.note} {sujets} {fail} onfermer={() => router.fermerFiche('note')} onchange={charger} />
  {/key}
{:else}
  <section class="v-card adm-card">
    <div class="nva-h">
      <h2 class="adm-t grow">Notes de version</h2>
      <Bouton compact onclick={() => router.ouvrirFiche('note', 'nouvelle')}><Icon name="plus" size={16} />Nouvelle note</Bouton>
    </div>
    <p class="v-note">Publiées, elles apparaissent dans Paramètres › Nouveautés, avec une pastille et un encart chez chaque utilisateur jusqu'à ce qu'il les lise. Un brouillon n'est visible qu'ici.</p>
    {#if lecture.data}<ul class="nva-liste">
      {#each notes as n (n.id)}
        <li>
          <button class="nva-item" onclick={() => router.ouvrirFiche('note', n.id)}>
            <span class="nva-item-t"><b>{titreNote(n)}</b>{#if n.title && n.version}<span class="v-mono v-mute">v{n.version}</span>{/if}</span>
            <span class="v-note">{[n.highlights.length && `${n.highlights.length} à la une`, ...RUBRIQUES.map((r) => n[r.cle].length && `${n[r.cle].length} ${r.titre.toLowerCase()}`)].filter(Boolean).join(' · ') || 'introduction seule'}</span>
            <span class="v-tag" class:ok={!!n.published_at}>{n.published_at ? dateNote(n.published_at) : 'brouillon'}</span>
          </button>
        </li>
      {:else}<li><EtatVide icone="info">Aucune note pour le moment.</EtatVide></li>{/each}
    </ul>{:else}<Attente texte="Lecture des notes…" erreur={lecture.erreur} reessayer={charger} />{/if}
  </section>
{/if}

<style>
  .adm-card { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .adm-t { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }
  .nva-h { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .nva-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .nva-item { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 2px 10px; width: 100%; padding: 10px 4px; border: 0; border-bottom: 1px solid var(--trait); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .nva-liste li:last-child .nva-item { border-bottom: 0; }
  .nva-item:hover { background: var(--papier); }
  .nva-item-t { display: flex; align-items: baseline; gap: 8px; min-width: 0; overflow-wrap: anywhere; }
  .nva-item .v-note { grid-column: 1; }
  .nva-item .v-tag { grid-column: 2; grid-row: 1 / span 2; }
</style>
