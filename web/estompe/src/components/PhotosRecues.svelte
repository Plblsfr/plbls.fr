<script lang="ts">
  import { Bouton, ChampRecherche, EtatVide, Icon, Modal, pluriel } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { platform, type PhotosRecues } from '../lib/platform'
  import { hrefs, router } from '../lib/route.svelte'
  import { fold } from '../lib/search'
  import { channelKey, dmKey, type ConvKey } from '../lib/types'
  import { notify } from '../lib/ui'
  import { pellicule } from '../sections/pellicule/pellicule.svelte'
  import PelliculeImport from '../sections/pellicule/PelliculeImport.svelte'
  import Avatar from './Avatar.svelte'
  import Lightbox from './Lightbox.svelte'

  let photos = $state.raw<{ fichier: File; url: string }[]>([])
  let vue = $state<'photo' | 'choix' | 'import' | null>(null)
  let sansApercu = $state<string[]>([])
  let recherche = $state('')

  function vider() {
    for (const p of photos) URL.revokeObjectURL(p.url)
    photos = []
    sansApercu = []
    recherche = ''
    vue = null
  }

  function recevoir(lot: PhotosRecues) {
    if (lot.refusees) notify.fail(`${pluriel(lot.refusees, 'photo')} impossible${lot.refusees > 1 ? 's' : ''} à ouvrir`)
    if (!lot.fichiers.length) return
    vider()
    photos = lot.fichiers.map((fichier) => ({ fichier, url: URL.createObjectURL(fichier) }))
    vue = lot.ouvrir ? 'photo' : 'choix'
  }

  $effect(() => {
    const arreter = platform.photosRecues?.(recevoir)
    return () => { arreter?.(); vider() }
  })

  interface Destination { key: ConvKey; nom: string; detail: string; href: string; personne?: string }
  const destinations = $derived.by<Destination[]>(() => {
    if (vue !== 'choix') return []
    const q = fold(recherche.trim())
    return [
      ...app.dms.map((d) => ({ key: dmKey(d.id), nom: d.other.pseudo, detail: 'Message privé', href: hrefs.dm(d.id), personne: d.other.id })),
      ...app.servers.flatMap((s) => (app.details[s.id]?.channels ?? [])
        .filter((c) => c.kind === 'text' && app.can(s.id, 'send_messages', c.id) && app.can(s.id, 'attach_files', c.id))
        .map((c) => ({ key: channelKey(c.id), nom: c.name, detail: s.name, href: hrefs.channel(s.id, c.id) }))),
    ].filter((d) => fold(d.nom).includes(q) || fold(d.detail).includes(q))
  })

  function joindre(d: Destination) {
    app.fichiersAJoindre = { key: d.key, fichiers: photos.map((p) => p.fichier) }
    vider()
    router.go(d.href)
  }

  function garder() {
    pellicule.importer(photos.map((p) => p.fichier))
    vider()
    vue = 'import'
  }
</script>

{#if vue === 'photo'}
  <Lightbox src={photos[0].url} name={photos[0].fichier.name} onerreur={() => (vue = 'choix')} onclose={vider}>
    {#snippet action()}<button class="lightbox-ib" onclick={() => (vue = 'choix')} aria-label="Envoyer ou garder" title="Envoyer ou garder"><Icon name="envoi" size={18} /></button>{/snippet}
  </Lightbox>
{:else if vue === 'choix'}
  <Modal title={photos.length > 1 ? `Envoyer ${photos.length} photos` : 'Envoyer la photo'} onclose={vider}>
    <div class="recues">
      <ul class="recues-photos" aria-label="Photos reçues">
        {#each photos as p (p.url)}<li>{#if sansApercu.includes(p.url)}<span class="recues-nom-seul">{p.fichier.name}</span>{:else}<img src={p.url} alt={p.fichier.name} onerror={() => sansApercu.push(p.url)} />{/if}</li>{/each}
      </ul>
      {#if app.pellicule}<Bouton variante="contour" bloc icone="image" onclick={garder}>Ajouter à Pellicule</Bouton>{/if}
      <ChampRecherche label="Rechercher une conversation" bind:valeur={recherche} />
      {#if destinations.length}
        <ul class="recues-liste" aria-label="Conversations">
          {#each destinations as d (d.key)}
            <li><button class="v-mi" onclick={() => joindre(d)}>
              {#if d.personne}<Avatar pseudo={d.nom} userId={d.personne} size="sm" />{:else}<span class="recues-salon" aria-hidden="true"><Icon name="hash" size={16} /></span>{/if}
              <span class="v-ell recues-nom">{d.nom}</span>
              <span class="v-mute v-ell recues-detail">{d.detail}</span>
            </button></li>
          {/each}
        </ul>
      {:else}
        <EtatVide discret texte="Aucune conversation trouvée." />
      {/if}
    </div>
  </Modal>
{:else if vue === 'import'}
  <PelliculeImport depot={false} onclose={() => (vue = null)} />
{/if}

<style>
  .recues { display: flex; flex-direction: column; gap: 12px; }
  .recues ul { margin: 0; padding: 0; list-style: none; }
  .recues-photos { display: flex; gap: 8px; overflow-x: auto; }
  .recues-photos li { flex: none; }
  .recues-photos img, .recues-nom-seul { display: block; width: 88px; height: 88px; overflow: hidden; border-radius: var(--r-s); background: var(--surface-2); object-fit: cover; }
  .recues-nom-seul { padding: 8px; color: var(--gris); font-size: 12px; overflow-wrap: anywhere; }
  .recues-liste { max-height: 45dvh; overflow-y: auto; }
  .recues-liste .v-mi { width: 100%; height: auto; min-height: 44px; }
  .recues-salon { display: grid; place-items: center; flex: none; width: 28px; color: var(--gris); }
  .recues-nom { min-width: 0; }
  .recues-detail { flex: 0 1 auto; margin-left: auto; font-size: 12px; }
</style>
