<script lang="ts">
  import { Icon, Loader, octets } from '@plbls/ui-svelte'
  import AttachmentView from './AttachmentView.svelte'
  import { ApiError } from '../lib/api'
    import { notify } from '../lib/ui'
  import { uploadAttachment } from '../blocks/videos/video'
  import type { Attachment } from '../lib/types'

  export interface EditItem { key: number; att?: Attachment; name: string; failed?: boolean }

  let { items = $bindable(), canAttach, max = 10 }: { items: EditItem[]; canAttach: boolean; max?: number } = $props()

  // svelte-ignore state_referenced_locally
  let seq = items.length
  let from = -1
  let over = $state(false)

  export async function add(list: Iterable<File>) {
    if (!canAttach) return
    for (const file of list) {
      if (items.length >= max) return void notify.info(`${max} fichiers maximum par message`)
      items.push({ key: ++seq, name: file.name })
      const entry = items[items.length - 1] // proxy réactif de l'élément ajouté
      try {
        entry.att = await uploadAttachment(file)
        entry.name = entry.att.name
      } catch (e) {
        entry.failed = true
        notify.error(e instanceof ApiError ? e : new Error(), `Envoi de « ${file.name} » impossible`)
        if (!(e instanceof ApiError) && e instanceof Error && e.message) notify.info(e.message)
      }
    }
  }

  const move = (to: number) => {
    if (from < 0 || from === to) return
    const [it] = items.splice(from, 1)
    items.splice(to, 0, it)
    from = -1
  }

  function ondrop(e: DragEvent) {
    if (!e.dataTransfer?.files.length) return
    e.preventDefault()
    over = false
    void add(e.dataTransfer.files)
  }
</script>

{#if items.length || canAttach}
  <div class="pending" class:over role="group" aria-label="Pièces jointes"
    ondragover={(e) => { if (e.dataTransfer?.types.includes('Files')) { e.preventDefault(); over = true } }}
    ondragleave={() => (over = false)} {ondrop}>
    {#each items as it, i (it.key)}
      <span class="edit-att" role="listitem" draggable="true" ondragstart={() => (from = i)} ondragover={(e) => { if (from >= 0) e.preventDefault() }} ondrop={(e) => { if (from >= 0) { e.preventDefault(); e.stopPropagation(); move(i) } }}>
        {#if it.att && it.att.mime.startsWith('image/') && !it.att.expired}
          <span class="thumb"><AttachmentView attachment={it.att} /></span>
        {:else}
          <span class="file-chip" class:expired={it.failed || it.att?.expired}>
            <Icon name="trombone" size={15} /> <span class="v-ell">{it.name}</span>
            <span class="file-chip-size">{it.failed ? 'échec' : it.att ? octets(it.att.size) : ''}</span>
            {#if !it.att && !it.failed}<Loader size="sm" label="Envoi de {it.name}" />{/if}
          </span>
        {/if}
        <button class="edit-att-x" onclick={() => items.splice(i, 1)} aria-label="Retirer {it.name}"><Icon name="x" size={14} /></button>
      </span>
    {/each}
    {#if !items.length}<span class="edit-att-empty">Aucune pièce jointe : glisse ou colle un fichier.</span>{/if}
  </div>
{/if}

<style>
  .pending { padding: 8px 0 0; }
  .edit-att { position: relative; display: inline-flex; cursor: grab; }
  .edit-att :global(.thumb) { width: 72px; height: 72px; border-radius: 12px; }
  .edit-att :global(.thumb img) { pointer-events: none; }
  .edit-att-x { position: absolute; top: -8px; right: -8px; display: grid; place-items: center; width: 24px; height: 24px; padding: 0; border: 0; border-radius: 50%; background: var(--encre); color: var(--papier); cursor: pointer; z-index: 1; }
  .edit-att-x:focus-visible { outline: none; box-shadow: var(--anneau); }
  .edit-att-empty { display: inline-flex; align-items: center; min-height: 40px; padding: 0 14px; border: 1.5px dashed var(--trait-fort); border-radius: 12px; color: var(--gris); font-size: 13px; }
  .over { outline: 2px dashed var(--rose-fonce); outline-offset: 4px; border-radius: 12px; }
  @media (pointer: coarse) { .edit-att-x { top: -16px; right: -16px; width: 44px; height: 44px; border: 9px solid transparent; background-clip: padding-box; } }
</style>
