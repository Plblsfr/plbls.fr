<script lang="ts">
  import { api } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../lib/ui'
  import { sizeLabel } from '../../lib/files'
  import type { ServerDetail } from '../../lib/types'
  import Icon from '../../components/Icon.svelte'
  import { soundboard } from './soundboard.svelte'
  import { FORMATS_SON, SON_TAILLE_MAX, SONS_PAR_SERVEUR, nomPropose, nomValide } from './sons'

  let { detail }: { detail: ServerDetail } = $props()

  const sid = $derived(detail.server.id)
  const owner = $derived(detail.server.owner_id === app.meId)
  const sons = $derived(soundboard.duServeur(sid))
  const author = (id: string) => detail.members.find((m) => m.id === id)?.pseudo ?? 'ancien membre'
  const canEdit = (s: { created_by: string }) => owner || s.created_by === app.meId
  let pending = $state<{ file: File; url: string; name: string } | null>(null)
  let over = $state(false)
  let renaming = $state<Record<string, string>>({})
  let ecoute: HTMLAudioElement | null = null
  $effect(() => { const u = pending?.url; return () => { if (u) URL.revokeObjectURL(u) } })
  $effect(() => () => ecoute?.pause())

  async function run(fn: () => Promise<unknown>, ok?: string) {
    try {
      await fn()
      if (ok) notify.ok(ok)
    } catch (e) {
      notify.error(e)
    }
  }

  function stage(file?: File) {
    if (!file) return
    if (!FORMATS_SON.includes(file.type)) return notify.fail('Son MP3, OGG ou WAV attendu')
    if (file.size > SON_TAILLE_MAX) return notify.fail(`Son trop lourd : ${sizeLabel(SON_TAILLE_MAX)} au plus`)
    pending = { file, url: URL.createObjectURL(file), name: nomPropose(file.name) }
  }
  const pick = (e: Event) => {
    const input = e.currentTarget as HTMLInputElement
    const file = input.files?.[0]
    input.value = ''
    stage(file)
  }
  function listen(url: string) {
    ecoute?.pause()
    ecoute = new Audio(url)
    ecoute.volume = 0.6
    void ecoute.play().catch(() => {})
  }
  const preview = (id: string) => run(async () => listen(await soundboard.url(id)))
  const add = () => run(async () => {
    await api.createSound(sid, pending!.name, pending!.file)
    pending = null
    await soundboard.load()
  }, 'Son ajouté')
  const rename = (id: string) => run(async () => { await api.renameSound(sid, id, renaming[id].trim()); delete renaming[id]; await soundboard.load() })
  const remove = (id: string) => run(async () => { await api.deleteSound(sid, id); await soundboard.load() })
</script>

<section class="v-card sb">
  <div class="sb-h"><h2 class="sb-t grow">Soundboard du serveur</h2><span class="v-mono v-mute">{sons.length} / {SONS_PAR_SERVEUR} sons</span></div>
  <p class="v-note">Joués depuis le bouton Soundboard d'un salon vocal, entendus par tous ses participants. MP3, OGG ou WAV de {sizeLabel(SON_TAILLE_MAX)} au plus.</p>
  {#if pending}
    <div class="v-well sb-pending">
      <button class="v-ib" onclick={() => listen(pending!.url)} aria-label="Écouter le son" title="Écouter"><Icon name="lecture" size={18} /></button>
      <div class="plbls-field grow">
        <label class="plbls-field__label" for="sb-name">Nom du son</label>
        <input id="sb-name" class="plbls-input" bind:value={pending.name} maxlength="32" placeholder="Klaxon" autocomplete="off" />
        <span class="v-note">1 à 32 caractères</span>
      </div>
      <div class="sb-acts">
        <button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => (pending = null)}>Annuler</button>
        <button class="plbls-button plbls-button--compact" disabled={!nomValide(pending.name)} onclick={add}>Ajouter</button>
      </div>
    </div>
  {:else if sons.length < SONS_PAR_SERVEUR}
    <div class="sb-drop" class:over role="group" aria-label="Ajouter un son" ondragover={(e) => { e.preventDefault(); over = true }} ondragleave={() => (over = false)} ondrop={(e) => { e.preventDefault(); over = false; stage(e.dataTransfer?.files[0]) }}>
      <span class="sb-drop-i"><Icon name="onde" size={28} /></span>
      <span class="grow sb-col"><b>Glisse un son ici</b><span class="v-note">MP3, OGG ou WAV · {sizeLabel(SON_TAILLE_MAX)} au plus</span></span>
      <label class="plbls-button plbls-button--compact plbls-button--contour">Ajouter un son<input type="file" accept={FORMATS_SON.join(',')} hidden onchange={pick} /></label>
    </div>
  {/if}
  {#each sons as s (s.id)}
    <div class="sb-row">
      <button class="v-ib" onclick={() => preview(s.id)} aria-label="Écouter {s.name}" title="Écouter"><Icon name="lecture" size={18} /></button>
      <div class="grow sb-col">
        {#if s.id in renaming}
          <input class="plbls-input" bind:value={renaming[s.id]} maxlength="32" aria-label="Nouveau nom de {s.name}" onkeydown={(ev) => { if (ev.key === 'Enter' && nomValide(renaming[s.id].trim())) void rename(s.id); if (ev.key === 'Escape') delete renaming[s.id] }} />
        {:else}
          <b class="v-ell">{s.name}</b>
        {/if}
        <span class="v-note">{author(s.created_by)}</span>
      </div>
      {#if canEdit(s)}
        <button class="v-ib sm" onclick={() => (s.id in renaming ? void rename(s.id) : (renaming[s.id] = s.name))} aria-label={s.id in renaming ? 'Valider le nom' : `Renommer ${s.name}`} title={s.id in renaming ? 'Valider' : 'Renommer'}><Icon name={s.id in renaming ? 'ok' : 'crayon'} size={14} /></button>
        <button class="v-ib sm dgr" onclick={() => remove(s.id)} aria-label="Supprimer {s.name}" title="Supprimer"><Icon name="corbeille" size={14} /></button>
      {/if}
    </div>
  {:else}
    <p class="v-note">Aucun son pour l'instant : ajoute le premier !</p>
  {/each}
</section>

<style>
  .sb { display: flex; flex-direction: column; gap: 10px; }
  .sb-h { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .sb-t { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }
  .sb-col { display: flex; flex-direction: column; min-width: 0; }
  .sb-acts { display: flex; gap: 8px; flex-wrap: wrap; }
  .sb-pending { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .sb-drop { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; padding: 20px; border: 1.5px dashed var(--trait-fort); border-radius: var(--r-l); }
  .sb-drop.over { border-color: var(--encre); background: var(--rose-doux); }
  .sb-drop-i { display: inline-flex; color: var(--rose-texte); }
  .sb-row { display: flex; align-items: center; gap: 12px; padding: 10px 0; box-shadow: 0 1px 0 var(--trait); }
  .sb-row:last-child { box-shadow: none; }
  @media (pointer: coarse) { .sb-row .v-ib { width: 44px; height: 44px; } }
</style>
