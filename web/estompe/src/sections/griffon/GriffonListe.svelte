<script lang="ts">
  import { BoutonIcone, Icon, ctx, menuFrom, type MenuItem } from '@plbls/ui-svelte'
  import type { Snippet } from 'svelte'
  import PersonneCompte from '../../components/PersonneCompte.svelte'
  import { app } from '../../lib/store.svelte'
  import type { Dossier, Genre, Note, Role } from './api'
  import { apercu } from './format'
  import { griffon } from './griffon.svelte'
  import { surligner } from './rendu'
  import { enumerer } from '../../lib/format'
  import { hrefDossier, hrefNote, quand } from './vues'

  export type Ligne = { note: Note; extrait?: string }

  let {
    dossiers = [],
    notes = [],
    vide = 'Aucune note ici.',
    menuDossier,
    menuNote,
    action,
  }: {
    dossiers?: Dossier[]
    notes?: Ligne[]
    vide?: string
    menuDossier?: (d: Dossier) => MenuItem[]
    menuNote?: (n: Note) => MenuItem[]
    action?: Snippet<[Note | Dossier]>
  } = $props()
</script>

{#snippet gens(genre: Genre, id: string, role: Role)}
  {@const recu = role === 'owner' ? undefined : griffon.recu(genre, id)}
  {@const donnes = role === 'owner' ? griffon.donnes(genre, id) : []}
  {#if recu}<small class="grf-item-gens">De <PersonneCompte sub={recu.owner} nom={recu.owner_name || 'quelqu’un'} /></small>
  {:else if donnes.length}<small class="grf-item-gens v-ell">Avec {enumerer(donnes.map((p) => app.nomDuCompte(p.account, p.name || p.email)))}</small>{/if}
{/snippet}

{#snippet plus(nom: string, items: MenuItem[])}
  {#if items.length}<BoutonIcone icone="more" label="Actions de « {nom} »" class="v-survol" aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, items)} />{/if}
{/snippet}

{#if !dossiers.length && !notes.length}
  <p class="grf-vide">{vide}</p>
{:else}
  <ul class="grf-liste">
    {#each dossiers as d (d.id)}
      <li class="grf-item">
        <a class="grf-item-lien" use:ctx={() => menuDossier?.(d) ?? []} href={d.deleted_at ? undefined : hrefDossier(d.id)} aria-disabled={d.deleted_at ? 'true' : undefined}>
          <span class="grf-item-ico" aria-hidden="true"><Icon name="dossier" size={18} /></span>
          <span class="grf-item-corps">
            <strong class="v-ell">{d.name}</strong>
            <small>{d.deleted_at ? `Supprimé ${quand(d.deleted_at)}` : 'Dossier'}{d.role === 'read' ? ' · peut lire' : d.role === 'write' ? ' · peut modifier' : ''}</small>{@render gens('folder', d.id, d.role)}
          </span>
        </a>
        {#if action}{@render action(d)}{:else}{@render plus(d.name, menuDossier?.(d) ?? [])}{/if}
      </li>
    {/each}
    {#each notes as l (l.note.id)}
      {@const n = l.note}
      <li class="grf-item">
        <a class="grf-item-lien" use:ctx={() => menuNote?.(n) ?? []} href={hrefNote(n.id)}>
          <span class="grf-item-ico" aria-hidden="true"><Icon name="file" size={18} /></span>
          <span class="grf-item-corps">
            <strong class="v-ell">{n.title || 'Sans titre'}</strong>
            <span class="grf-item-apercu">
              {#if l.extrait}{#each surligner(l.extrait) as m, i (i)}{#if m.trouve}<mark>{m.texte}</mark>{:else}{m.texte}{/if}{/each}{:else}{apercu(n.content) || 'Note vide'}{/if}
            </span>
            <small>{n.deleted_at ? `Supprimée ${quand(n.deleted_at)}` : quand(n.updated_at)}{n.role === 'read' ? ' · peut lire' : n.role === 'write' ? ' · peut modifier' : ''}{n.tags.length ? ` · ${n.tags.map((t) => `#${t}`).join(' ')}` : ''}</small>{@render gens('note', n.id, n.role)}
          </span>
        </a>
        {#if action}{@render action(n)}{:else}{@render plus(n.title || 'Sans titre', menuNote?.(n) ?? [])}{/if}
      </li>
    {/each}
  </ul>
{/if}
