<script lang="ts">
  import { Attente, Icon, Modal, Alerte, Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { entracteApi } from './api'
  import { messageOf, notify } from '$socle/lib/ui'
  import { serviceName, serviceOf } from './arr'
  import type { RequestKind } from '$apps/entracte/entracte'
  import { changedChoice, folderKept, freeSpace, initialChoice, type SendChoice, type SendOptions } from './entracte'

  let { kind, tmdbId, title, onclose, ondone }: { kind: RequestKind; tmdbId: number; title: string; onclose: () => void; ondone: () => void } = $props()

  let options = $state<SendOptions | null>(null)
  let choice = $state<SendChoice | null>(null)
  let initial: SendChoice | null = null
  let seasons = $state<{ number: number; title: string }[]>([])
  let chosen = $state<number[]>([])
  let search = $state(true)
  let unavailable = $state('')
  let panne = $state('')
  let error = $state('')
  let busy = $state(false)

  const service = $derived(serviceOf(kind))
  const nom = $derived(serviceName(service))

  async function lire() {
    try {
      const o = await entracteApi.sendOptions(kind)
      options = o
      initial = initialChoice(o)
      choice = initialChoice(o)
      if (!choice) unavailable = `${nom} ne déclare aucun emplacement ou aucun profil de qualité.`
      panne = ''
    } catch (e) { panne = messageOf(e, `Les réglages de ${nom} ne répondent pas.`) }
  }

  $effect(() => {
    let gone = false
    void lire()
    if (kind === 'series') {
      void entracteApi.series(tmdbId).then((s) => {
        if (gone) return
        seasons = s.seasons.filter((x) => x.number > 0).map((x) => ({ number: x.number, title: x.title }))
        chosen = seasons.map((x) => x.number)
      }).catch(() => {})
    }
    return () => { gone = true }
  })

  const toggleTag = (id: number) => { if (choice) choice.tags = choice.tags.includes(id) ? choice.tags.filter((t) => t !== id) : [...choice.tags, id] }
  const toggleSeason = (n: number) => { chosen = chosen.includes(n) ? chosen.filter((x) => x !== n) : [...chosen, n] }

  async function send() {
    busy = true
    error = ''
    try {
      const partielle = kind === 'series' && seasons.length > 0 && chosen.length < seasons.length
      const r = await entracteApi.arrAdd(service, { tmdb_id: tmdbId, ...changedChoice(initial, choice), ...(partielle ? { seasons: [...chosen].sort((a, b) => a - b) } : {}), search })
      if (r.folder_kept) notify.fail(folderKept(title, nom))
      else notify.ok(`« ${title} » ajouté à ${nom}${search ? ', recherche lancée' : ''}.`)
      ondone()
      onclose()
    } catch (e) {
      error = messageOf(e, `${nom} n’a pas pu ajouter ce titre.`)
    } finally { busy = false }
  }
</script>

<Modal title="Ajouter « {title} »" {onclose}>
  <form class="aj" onsubmit={(e) => { e.preventDefault(); void send() }}>
    {#if unavailable}
      <Alerte ton="danger">{unavailable} Le titre peut être ajouté avec les réglages habituels de {nom}.</Alerte>
    {:else if !options || !choice}
      <Attente erreur={panne && `${panne} Tu peux aussi ajouter ce titre tout de suite, avec les réglages habituels de ${nom}.`} reessayer={lire} texte="Lecture des réglages…" />
    {:else}
      <p class="v-note">L’ajout ne crée pas de demande : le titre entre dans la bibliothèque dès qu’un fichier est importé.</p>
      <label class="adm-champ"><span>Emplacement</span>
        <select class="plbls-select" bind:value={choice.folder}>{#each options.folders as f (f.path)}<option value={f.path}>{f.path}{freeSpace(f.free) ? ` · ${freeSpace(f.free)}` : ''}</option>{/each}</select>
      </label>
      <label class="adm-champ"><span>Profil de qualité</span>
        <select class="plbls-select" bind:value={choice.profile}>{#each options.profiles as p (p.id)}<option value={p.id}>{p.name || `Profil ${p.id}`}</option>{/each}</select>
      </label>
      {#if options.tags.length}
        <fieldset class="aj-groupe"><legend>Tags</legend>
          {#each options.tags as t (t.id)}<label class="adm-coche"><input class="adm-case" type="checkbox" checked={choice.tags.includes(t.id)} onchange={() => toggleTag(t.id)} /> {t.label || `Tag ${t.id}`}</label>{/each}
        </fieldset>
      {/if}
    {/if}
    {#if seasons.length}
      <fieldset class="aj-groupe"><legend>Saisons surveillées</legend>
        {#each seasons as s (s.number)}<label class="adm-coche"><input class="adm-case" type="checkbox" checked={chosen.includes(s.number)} onchange={() => toggleSeason(s.number)} /> {s.title || `Saison ${s.number}`}</label>{/each}
      </fieldset>
    {/if}
    <Interrupteur bind:checked={search}>Lancer la recherche dès l’ajout</Interrupteur>
    {#if error}<Alerte ton="danger">{error}</Alerte>{/if}
    <div class="v-actions">
      <Bouton variante="contour" onclick={onclose}>Annuler</Bouton>
      <Bouton type="submit" disabled={busy || (!choice && !unavailable && !panne) || (seasons.length > 0 && !chosen.length)}><Icon name="plus" size={16} /> Ajouter à {nom}</Bouton>
    </div>
  </form>
</Modal>

<style>
  .aj { display: flex; flex-direction: column; gap: var(--espace-3); }
  .aj-groupe { margin: 0; padding: 0; border: 0; display: flex; flex-wrap: wrap; gap: 0 var(--espace-4); }
  .aj-groupe legend { padding: 0; margin-bottom: var(--espace-1); font-size: 13px; font-weight: 600; }
</style>
