<script lang="ts">
  import { Attente, confirmer, Icon, BoutonIcone, Bouton } from '@plbls/ui-svelte'
  import { api } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../lib/ui'
  import { sizeLabel } from '../../lib/files'
  import type { ServerDetail } from '../../lib/types'
  import { Recorder } from '../../lib/recorder.svelte'
  import { micCause } from '../vocal/voice.svelte'
  import { soundboard } from './soundboard.svelte'
  import { FORMATS_SON, SON_DUREE_MAX_MS, SON_TAILLE_MAX, SONS_PAR_SERVEUR, decoderMono, extrait, nomPropose, nomValide, prise, type Prise } from './sons'

  let { detail }: { detail: ServerDetail } = $props()

  const sid = $derived(detail.server.id)
  const owner = $derived(detail.server.owner_id === app.meId)
  const sons = $derived(soundboard.duServeur(sid))
  const author = (id: string) => detail.members.find((m) => m.id === id)?.pseudo ?? 'ancien membre'
  const canEdit = (s: { created_by: string }) => owner || s.created_by === app.meId
  let pending = $state<{ file: File; url: string; name: string; prise?: Prise } | null>(null)
  const rec = new Recorder()
  let ouverture = $state(false)
  let conversion = $state(false)
  const barres = $derived(rec.levels.slice(-40))
  const chrono = (ms: number) => `${Math.floor(ms / 1000)},${Math.floor((ms % 1000) / 100)} s`
  let over = $state(false)
  let renaming = $state<Record<string, string>>({})
  let ecoute: HTMLAudioElement | null = null
  $effect(() => { const u = pending?.url; return () => { if (u) URL.revokeObjectURL(u) } })
  $effect(() => () => ecoute?.pause())
  $effect(() => () => rec.cancel())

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
  async function enregistrer() {
    ouverture = true
    try {
      await rec.start({ max: SON_DUREE_MAX_MS, traitement: false })
    } catch (e) {
      rec.cancel()
      notify.fail(micCause(e))
    } finally {
      ouverture = false
    }
  }
  function fichier(p: Prise) {
    const file = new File([extrait(p)], 'enregistrement.wav', { type: 'audio/wav' })
    return { file, url: URL.createObjectURL(file), prise: p }
  }
  async function arreter() {
    await rec.stop()
    const take = rec.take
    rec.cancel()
    if (!take) return
    conversion = true
    try {
      pending = { ...fichier(prise(await decoderMono(take.blob))), name: 'Enregistrement' }
    } catch {
      notify.fail("L'enregistrement n'a pas pu être lu")
    } finally {
      conversion = false
    }
  }
  function rogner(p: Prise, borne: 'debut' | 'fin', champ: HTMLInputElement) {
    const n = Math.round(Number(champ.value) * p.frequence)
    const q = { ...p, [borne]: borne === 'debut' ? Math.min(n, p.fin - 1) : Math.max(n, p.debut + 1) }
    champ.value = String(q[borne] / p.frequence)
    if (pending) pending = { ...pending, ...fichier(q) }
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
  const remove = async (id: string, nom: string) => {
    if (await confirmer({ titre: `Supprimer le son « ${nom} » ?`, message: 'Plus personne ne pourra le jouer sur ce serveur. On ne peut pas revenir en arrière.', action: 'Supprimer', destructif: true })) void run(async () => { await api.deleteSound(sid, id); await soundboard.load() }, 'Son supprimé.')
  }
</script>

<section class="v-card sb">
  <div class="sb-h"><h2 class="sb-t grow">Soundboard du serveur</h2><span class="v-mono v-mute">{sons.length} / {SONS_PAR_SERVEUR} sons</span></div>
  <p class="v-note">Joués depuis le bouton Soundboard d'un salon vocal, entendus par tous ses participants. MP3, OGG ou WAV de {sizeLabel(SON_TAILLE_MAX)} au plus, ou enregistré au micro ({SON_DUREE_MAX_MS / 1000} s au plus).</p>
  {#if rec.state === 'recording' || conversion}
    <div class="v-well sb-rec" role="group" aria-label="Enregistrement au micro">
      {#if conversion}
        <span class="v-note grow">Préparation du son…</span>
      {:else}
        <BoutonIcone icone="corbeille" label="Annuler l'enregistrement" titre="Annuler" class="dgr" onclick={() => rec.cancel()} />
        <span class="sb-chrono" aria-live="off"><i></i>{chrono(rec.elapsed)} / {SON_DUREE_MAX_MS / 1000} s</span>
        <span class="sb-onde grow" aria-hidden="true">{#each barres as v, i (i)}<span style="height: {Math.max(8, v)}%"></span>{/each}</span>
        <Bouton compact icone="ok" onclick={arreter}>Terminer</Bouton>
      {/if}
    </div>
  {:else if pending}
    <div class="v-well sb-pending">
      <BoutonIcone icone="lecture" label="Écouter le son" titre="Écouter" onclick={() => listen(pending!.url)} />
      <div class="plbls-field grow">
        <label class="plbls-field__label" for="sb-name">Nom du son</label>
        <input id="sb-name" class="plbls-input" bind:value={pending.name} maxlength="32" placeholder="Klaxon" autocomplete="off" />
        <span class="v-note">1 à 32 caractères</span>
      </div>
      {#if pending.prise}
        {@const p = pending.prise}
        {@const total = p.echantillons.length / p.frequence}
        <div class="sb-rogne">
          <label class="sb-borne"><span class="v-note">Début</span><input type="range" min="0" max={total} step="0.05" value={p.debut / p.frequence} onchange={(e) => rogner(p, 'debut', e.currentTarget)} /></label>
          <label class="sb-borne"><span class="v-note">Fin</span><input type="range" min="0" max={total} step="0.05" value={p.fin / p.frequence} onchange={(e) => rogner(p, 'fin', e.currentTarget)} /></label>
          <span class="v-mono v-mute">{chrono(((p.fin - p.debut) / p.frequence) * 1000)}</span>
        </div>
      {/if}
      <div class="sb-acts">
        <Bouton variante="contour" compact onclick={() => (pending = null)}>Annuler</Bouton>
        <Bouton compact disabled={!nomValide(pending.name)} onclick={add}>Ajouter</Bouton>
      </div>
    </div>
  {:else if sons.length < SONS_PAR_SERVEUR}
    <div class="sb-drop" class:over role="group" aria-label="Ajouter un son" ondragover={(e) => { e.preventDefault(); over = true }} ondragleave={() => (over = false)} ondrop={(e) => { e.preventDefault(); over = false; stage(e.dataTransfer?.files[0]) }}>
      <span class="sb-drop-i"><Icon name="onde" size={28} /></span>
      <span class="grow sb-col"><b>Glisse un son ici</b><span class="v-note">MP3, OGG ou WAV · {sizeLabel(SON_TAILLE_MAX)} au plus</span></span>
      <div class="sb-acts">
        <Bouton variante="contour" compact icone="mic" occupe={ouverture} onclick={enregistrer}>Enregistrer</Bouton>
        <label class="plbls-button plbls-button--compact plbls-button--contour">Ajouter un son<input type="file" accept={FORMATS_SON.join(',')} hidden onchange={pick} /></label>
      </div>
    </div>
  {/if}
  {#each sons as s (s.id)}
    <div class="sb-row">
      <BoutonIcone icone="lecture" label="Écouter {s.name}" titre="Écouter" onclick={() => preview(s.id)} />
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
        <BoutonIcone icone="corbeille" label="Supprimer {s.name}" titre="Supprimer" taille="sm" tailleIcone={14} class="dgr" onclick={() => remove(s.id, s.name)} />
      {/if}
    </div>
  {:else}
    {#if soundboard.lue}<p class="v-note">Aucun son pour l'instant : ajoute le premier !</p>{:else}<Attente texte="Lecture des sons…" erreur={soundboard.erreur} reessayer={() => soundboard.load()} />{/if}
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
  .sb-rec { display: flex; align-items: center; gap: 12px; }
  .sb-chrono { display: inline-flex; align-items: center; gap: 8px; font-family: var(--f-mono); font-size: 13px; font-variant-numeric: tabular-nums; color: var(--encre); white-space: nowrap; }
  .sb-chrono i { width: 10px; height: 10px; border-radius: 50%; background: var(--danger); animation: sb-pulse 1.2s ease-in-out infinite; }
  .sb-onde { display: flex; align-items: center; gap: 2px; height: 32px; min-width: 60px; color: var(--rose-fonce); }
  .sb-onde span { flex: 1; max-width: 3px; min-height: 3px; border-radius: 2px; background: currentColor; }
  .sb-rogne { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; flex-basis: 100%; }
  .sb-borne { display: flex; align-items: center; gap: 8px; flex: 1; min-width: 160px; }
  .sb-borne input { flex: 1; min-width: 0; }
  @keyframes sb-pulse { 50% { opacity: 0.3; } }
  @media (prefers-reduced-motion: reduce) { .sb-chrono i { animation: none; } }
  :global(:root[data-motion='reduit']) .sb-chrono i { animation: none; }
  .sb-row { display: flex; align-items: center; gap: 12px; padding: 10px 0; box-shadow: 0 1px 0 var(--trait); }
  .sb-row:last-child { box-shadow: none; }
  @media (pointer: coarse) { .sb-row :global(.v-ib) { width: 44px; height: 44px; } }
</style>
