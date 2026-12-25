<script lang="ts">
  import { BoutonIcone, Icon, ctx, menuFrom, type MenuItem } from '@plbls/ui-svelte'
  import type { Snippet } from 'svelte'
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
            <small>{d.deleted_at ? `Supprimé ${quand(d.deleted_at)}` : 'Dossier'}{d.role === 'read' ? ' · lecture seule' : d.role === 'write' ? ' · partagé' : ''}</small>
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
            <small>{n.deleted_at ? `Supprimée ${quand(n.deleted_at)}` : quand(n.updated_at)}{n.role === 'read' ? ' · lecture seule' : n.role === 'write' ? ' · partagée' : ''}{n.tags.length ? ` · ${n.tags.map((t) => `#${t}`).join(' ')}` : ''}</small>
          </span>
        </a>
        {#if action}{@render action(n)}{:else}{@render plus(n.title || 'Sans titre', menuNote?.(n) ?? [])}{/if}
      </li>
    {/each}
  </ul>
{/if}
