<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../../components/Icon.svelte'
  import { ctx, type MenuItem } from '../../lib/ctxmenu.svelte'
  import type { Dossier, Note } from './api'
  import { apercu } from './format'
  import { surligner } from './rendu'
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

{#if !dossiers.length && !notes.length}
  <p class="grf-vide">{vide}</p>
{:else}
  <ul class="grf-liste">
    {#each dossiers as d (d.id)}
      <li class="grf-item" use:ctx={() => menuDossier?.(d) ?? []}>
        <a class="grf-item-lien" href={d.deleted_at ? undefined : hrefDossier(d.id)} aria-disabled={d.deleted_at ? 'true' : undefined}>
          <span class="grf-item-ico" aria-hidden="true"><Icon name="dossier" size={18} /></span>
          <span class="grf-item-corps">
            <strong class="truncate">{d.name}</strong>
            <small>{d.deleted_at ? `Supprimé ${quand(d.deleted_at)}` : 'Dossier'}{d.role === 'read' ? ' · lecture seule' : d.role === 'write' ? ' · partagé' : ''}</small>
          </span>
        </a>
        {#if action}{@render action(d)}{/if}
      </li>
    {/each}
    {#each notes as l (l.note.id)}
      {@const n = l.note}
      <li class="grf-item" use:ctx={() => menuNote?.(n) ?? []}>
        <a class="grf-item-lien" href={hrefNote(n.id)}>
          <span class="grf-item-ico" aria-hidden="true"><Icon name="file" size={18} /></span>
          <span class="grf-item-corps">
            <strong class="truncate">{n.title || 'Sans titre'}</strong>
            <span class="grf-item-apercu">
              {#if l.extrait}{#each surligner(l.extrait) as m, i (i)}{#if m.trouve}<mark>{m.texte}</mark>{:else}{m.texte}{/if}{/each}{:else}{apercu(n.content) || 'Note vide'}{/if}
            </span>
            <small>{n.deleted_at ? `Supprimée ${quand(n.deleted_at)}` : quand(n.updated_at)}{n.role === 'read' ? ' · lecture seule' : n.role === 'write' ? ' · partagée' : ''}{n.tags.length ? ` · ${n.tags.map((t) => `#${t}`).join(' ')}` : ''}</small>
          </span>
        </a>
        {#if action}{@render action(n)}{/if}
      </li>
    {/each}
  </ul>
{/if}
