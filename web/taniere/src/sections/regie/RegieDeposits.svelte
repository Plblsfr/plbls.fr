<script lang="ts">
  import { Icon, EtatVide, Bouton, Attente } from '@plbls/ui-svelte'
  import { completerEntete } from '$socle/lib/entete.svelte'
  import { notify, messageOf } from '$socle/lib/ui'
  import { garderPlace } from '$socle/lib/place.svelte'
  import RegieDeposit from './RegieDeposit.svelte'
  import { bytes, depositComplete, regieApi, type Deposit, type Deposits } from './regie'

  let data = $state<Deposits | null>(null)
  let erreur = $state('')
  let busy = $state(false)
  let opened = $state('')
  let picker = $state<HTMLInputElement>()

  async function load() {
    try { data = await regieApi.deposits(); erreur = '' } catch (e) { erreur = messageOf(e, 'Impossible de lire les dépôts pour le moment. Les fichiers déjà envoyés sont gardés.') }
  }
  $effect(() => { void load() })

  async function create(e: Event & { currentTarget: HTMLInputElement }) {
    const fichier = e.currentTarget.files?.[0]
    e.currentTarget.value = ''
    if (fichier) await deposer(fichier)
  }

  function lacher(e: DragEvent) {
    if (!e.dataTransfer?.types.includes('Files')) return
    e.preventDefault()
    const fichier = [...e.dataTransfer.files].find((f) => /\.torrent$/i.test(f.name))
    if (!fichier) notify.fail('Glisse un fichier .torrent.')
    else if (!busy && data) void deposer(fichier)
  }

  async function deposer(fichier: File) {
    busy = true
    try {
      const d = await regieApi.createDeposit(fichier)
      opened = d.id
      await load()
    } catch (err) { notify.error(err, 'Ce fichier .torrent n’a pas pu être déposé') } finally { busy = false }
  }

  function changed(d: Deposit | null, id: string) {
    if (!data) return
    data = { ...data, items: d ? data.items.map((x) => (x.id === id ? d : x)) : data.items.filter((x) => x.id !== id) }
    if (!d) { opened = ''; void load() }
  }

  completerEntete(() => ({ detail: data ? `${bytes(data.used) || '0 o'} sur ${bytes(data.limit)}` : undefined, action }))
</script>

{#snippet action()}<Bouton variante={data?.items.some((d) => d.state === 'upload' && !depositComplete(d)) ? 'contour' : undefined} disabled={busy || !data} onclick={() => picker?.click()}><Icon name="plus" size={16} />Déposer un .torrent</Bouton>{/snippet}

<svelte:window ondragover={(e) => { if (e.dataTransfer?.types.includes('Files')) e.preventDefault() }} ondrop={lacher} />

<div class="film-page" use:garderPlace>
  <input class="v-sr" type="file" accept=".torrent,application/x-bittorrent" aria-label="Fichier .torrent" bind:this={picker} onchange={create} />
  <p class="v-note rg-aide">Dépose le .torrent donné par le tracker, puis ses fichiers : ils sont vérifiés, mis en partage dans qBittorrent, et peuvent rejoindre la bibliothèque.</p>

  {#if !data}
    <Attente {erreur} reessayer={load} texte="Lecture des dépôts…" />
  {:else if !data.items.length}
    <EtatVide icone="envoie">Aucun dépôt pour l’instant. <span class="a-la-souris">Glisse un .torrent ici, ou choisis-le avec le bouton.</span><span class="au-doigt">Choisis un .torrent avec le bouton.</span></EtatVide>
  {:else}
    <ul class="rg-list">
      {#each data.items as d (d.id)}
        <li><RegieDeposit deposit={d} open={opened === d.id} ontoggle={() => (opened = opened === d.id ? '' : d.id)} onchange={(n) => changed(n, d.id)} /></li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .rg-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--espace-2); }
  .rg-aide { margin: 0; }
</style>
