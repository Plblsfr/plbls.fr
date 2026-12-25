<script lang="ts">
  import { Icon, pluriel } from '@plbls/ui-svelte'
  import { hrefPartage, type GenrePartage } from '../lib/partage'
  import { griffonApi, griffonOn } from '../sections/griffon/api'
  import { apercu } from '../sections/griffon/format'
  import { pelliculeApi, pelliculeOn } from '../sections/pellicule/api'

  let { genre, id, onintegre }: { genre: GenrePartage; id: string; onintegre?: (integre: boolean) => void } = $props()

  let carte = $state.raw<{ titre: string; detail: string } | null>(null)

  async function lire(genre: GenrePartage, id: string) {
    if (genre === 'album') {
      if (!pelliculeOn()) return null
      const { album } = await pelliculeApi.album(id)
      return { titre: album.name, detail: pluriel(album.count, 'photo') }
    }
    if (!griffonOn()) return null
    if (genre === 'note') {
      const n = await griffonApi.lireNote(id)
      return n.deleted_at ? null : { titre: n.title || 'Sans titre', detail: apercu(n.content, 120) || 'Note vide' }
    }
    const s = await griffonApi.synchroniser(0)
    const d = s.folders.find((x) => x.id === id && !x.deleted_at)
    return d ? { titre: d.name, detail: pluriel(s.notes.filter((n) => n.folder_id === id && !n.deleted_at).length, 'note') } : null
  }

  $effect(() => {
    let perime = false
    carte = null
    lire(genre, id).catch(() => null).then((c) => { if (!perime) { carte = c; onintegre?.(!!c) } })
    return () => { perime = true }
  })
</script>

{#if carte}
  <a class="carte-partage" href={hrefPartage(genre, id)}>
    <span class="carte-partage-ico" aria-hidden="true"><Icon name={genre === 'album' ? 'image' : genre === 'note' ? 'file' : 'dossier'} size={20} /></span>
    <span class="carte-partage-texte"><b class="v-ell">{carte.titre}</b><span class="carte-partage-detail">{carte.detail}</span></span>
    <span class="carte-partage-ouvrir">Ouvrir</span>
  </a>
{/if}

<style>
  .carte-partage { display: flex; align-items: center; gap: 12px; width: min(420px, 100%); min-height: 64px; margin-top: 6px; padding: 10px 14px; border-radius: var(--r); background: var(--surface); box-shadow: inset 0 0 0 1px var(--trait-fort); color: var(--encre); text-decoration: none; }
  .carte-partage:hover { background: var(--papier-2); }
  .carte-partage:focus-visible { outline: none; box-shadow: var(--anneau); }
  .carte-partage-ico { display: grid; flex: none; place-items: center; width: 40px; height: 40px; border-radius: var(--r-s); background: var(--rose-doux); }
  .carte-partage-texte { display: flex; flex-direction: column; flex: 1; min-width: 0; }
  .carte-partage-detail { display: -webkit-box; overflow: hidden; color: var(--gris); font-size: 14px; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }
  .carte-partage-ouvrir { flex: none; font-size: 14px; font-weight: 600; }
</style>
