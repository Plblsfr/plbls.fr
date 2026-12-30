<script lang="ts">
  import { Alerte, Icon, Bouton, Attente, EtatVide, Etiquette, pluriel } from '@plbls/ui-svelte'
  import { completerEntete } from '../../../../socle/lib/entete.svelte'
  import { untrack } from 'svelte'
  import EditeurNote from './EditeurNote.svelte'
  import { api } from '../../../../apps/estompe/lib/api'
  import { router } from '../../../../socle/lib/route.svelte'
  import { RUBRIQUES, dateNote, decouperLigne, titreNote } from '../../../../apps/estompe/lib/nouveautes.svelte'
  import { Lecture } from '../../../../socle/lib/lecture.svelte'
  import type { ChangelogEntry } from '../../../../apps/estompe/lib/types'
  import { lireSaisie } from '../../../../socle/lib/saisies.svelte'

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

  const q = $derived(router.parametre('q'))
  const trouvees = $derived.by(() => {
    const mot = q.trim().toLocaleLowerCase('fr')
    return mot ? notes.filter((n) => [titreNote(n), n.version, n.intro, ...n.highlights, ...RUBRIQUES.flatMap((r) => n[r.cle])].join(' ').toLocaleLowerCase('fr').includes(mot)) : notes
  })
  const CATEGORIES = { new: 'nouveauté', improvements: 'amélioration', fixes: 'correction' } as const
  const resume = (n: ChangelogEntry) =>
    [n.highlights.length ? `${n.highlights.length} à la une` : '', ...RUBRIQUES.map((r) => (n[r.cle].length ? pluriel(n[r.cle].length, CATEGORIES[r.cle]) : ''))].filter(Boolean).join(' · ') || 'introduction seule'
  const aReprendre = (id: string) => !edition && lireSaisie(`note:${id}`) !== null

  completerEntete(() => (edition ? {} : { action, recherche: { label: 'Rechercher une note', placeholder: 'Version, titre ou mot', valeur: q, oninput: (v: string) => router.regler({ q: v }) } }))
</script>

{#snippet action()}<Bouton onclick={() => router.ouvrirFiche('note', 'nouvelle')}><Icon name="plus" size={16} />Écrire une note</Bouton>{/snippet}

{#if edition}
  {#key edition}
    <EditeurNote note={edition.note} {sujets} onfermer={() => router.fermerFiche('note')} onchange={charger} />
  {/key}
{:else}
  <section class="v-card adm-card">
    {#if aReprendre('nouvelle')}
      <Alerte icone={false}>Tu as une note commencée et pas enregistrée.{#snippet action()}<Bouton variante="lien" compact onclick={() => router.ouvrirFiche('note', 'nouvelle')}>Reprendre</Bouton>{/snippet}</Alerte>
    {/if}
    <p class="v-note">Publiées, elles apparaissent dans Paramètres › Nouveautés, avec une pastille et un encart chez chaque utilisateur jusqu'à ce qu'il les lise. Un brouillon n'est visible qu'ici.</p>
    {#if lecture.data}<ul class="nva-liste">
      {#each trouvees as n (n.id)}
        <li>
          <button class="nva-item" onclick={() => router.ouvrirFiche('note', n.id)}>
            <span class="nva-item-t"><b>{titreNote(n)}</b>{#if n.title && n.version}<span class="nva-version">v{n.version}</span>{/if}</span>
            <span class="v-note">{resume(n)}</span>
            <span class="nva-tags">{#if aReprendre(n.id)}<Etiquette ton="attention">à reprendre</Etiquette>{/if}<span class="v-tag" class:ok={!!n.published_at}>{n.published_at ? dateNote(n.published_at) : 'brouillon'}</span></span>
          </button>
        </li>
      {:else}<li><EtatVide icone="info">{q ? 'Aucune note ne correspond.' : 'Aucune note pour le moment.'}</EtatVide></li>{/each}
    </ul>{:else}<Attente texte="Lecture des notes…" erreur={lecture.erreur} reessayer={charger} />{/if}
  </section>
{/if}

<style>
  .adm-card { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .nva-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .nva-item { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 2px 10px; width: 100%; padding: 10px 4px; min-height: 44px; border: 0; border-bottom: 1px solid var(--trait); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .nva-liste li:last-child .nva-item { border-bottom: 0; }
  .nva-item:hover { background: var(--papier); }
  .nva-item-t { display: flex; align-items: baseline; gap: 8px; min-width: 0; overflow-wrap: anywhere; }
  .nva-item .v-note { grid-column: 1; }
  .nva-tags { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 6px; grid-column: 2; grid-row: 1 / span 2; }
  .nva-version { color: var(--gris); font-size: 14px; white-space: nowrap; }
  @media (max-width: 400px) {
    .nva-item { grid-template-columns: minmax(0, 1fr); }
    .nva-tags { grid-column: 1; grid-row: auto; justify-content: flex-start; }
  }
</style>
