<script lang="ts">
  import { Bouton, Icon, Modal, pluriel } from '@plbls/ui-svelte'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { platform, type PhotosRecues } from '../../../socle/lib/platform'
  import { conversationAvec, personnesProposees, salonsProposes, type Destinataire } from '../../../apps/estompe/lib/destinataires'
  import { router } from '../../../socle/lib/route.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { servicesInscrits, type ServiceInscrit } from '../../../socle/registre'
  import ChoixDestinataire from '../../../apps/estompe/components/ChoixDestinataire.svelte'
  import Lightbox from '../../../apps/estompe/components/Lightbox.svelte'

  let photos = $state.raw<{ fichier: File; url: string }[]>([])
  let vue = $state<'photo' | 'choix' | 'import' | null>(null)
  let sansApercu = $state<string[]>([])
  let occupe = $state('')

  type Rangement = NonNullable<ServiceInscrit['photos']>
  let Fenetre = $state.raw<Awaited<ReturnType<Rangement['fenetre']>>['default']>()
  const rangement = $derived(servicesInscrits().find((s) => s.photos && app.ouvert(s.id))?.photos)

  function vider() {
    for (const p of photos) URL.revokeObjectURL(p.url)
    photos = []
    sansApercu = []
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

  const gens = $derived(vue === 'choix' ? [...personnesProposees(), ...salonsProposes(['send_messages', 'attach_files'])] : [])

  async function joindre(d: Destinataire) {
    occupe = d.cle
    try {
      const { key, href } = await conversationAvec(d)
      app.fichiersAJoindre = { key, fichiers: photos.map((p) => p.fichier) }
      vider()
      router.go(href)
    } catch (e) {
      notify.error(e, 'La conversation n’a pas pu s’ouvrir')
    } finally {
      occupe = ''
    }
  }

  function garder(r: Rangement) {
    r.recevoir(photos.map((p) => p.fichier))
    vider()
    r.fenetre().then((f) => { if (!vue) { Fenetre = f.default; vue = 'import' } }, () => notify.fail('Tes photos s’ajoutent, mais leur avancement ne peut pas s’afficher.'))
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
      {#if rangement}<Bouton variante="contour" bloc icone="image" onclick={() => garder(rangement)}>{rangement.action}</Bouton>{/if}
      <ChoixDestinataire label="Envoyer à" placeholder="Une personne, un salon…" {gens} {occupe} introuvable="Personne ni salon à ce nom." onchoix={(d) => void joindre(d)} />
    </div>
  </Modal>
{:else if vue === 'import' && Fenetre}
  <Fenetre depot={false} onclose={() => (vue = null)} />
{/if}

<style>
  .recues { display: flex; flex-direction: column; gap: 12px; }
  .recues ul { margin: 0; padding: 0; list-style: none; }
  .recues-photos { display: flex; gap: 8px; overflow-x: auto; }
  .recues-photos li { flex: none; }
  .recues-photos img, .recues-nom-seul { display: block; width: 88px; height: 88px; overflow: hidden; border-radius: var(--r-s); background: var(--surface-2); object-fit: cover; }
  .recues-nom-seul { padding: 8px; color: var(--gris); font-size: 12px; overflow-wrap: anywhere; }
</style>
