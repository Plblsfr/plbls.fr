<script lang="ts">
  import { Modal } from '@plbls/ui-svelte'
  import ChoixDestinataire from '../estompe/components/ChoixDestinataire.svelte'
  import { conversationAvec, personnesProposees, salonsProposes, type Destinataire } from '../estompe/lib/destinataires'
  import { router } from '../../socle/lib/route.svelte'
  import { app } from '../estompe/lib/store.svelte'
  import { notify } from '../../socle/lib/ui'
  import { fichierCree, type Element } from './actions'

  let { p, onclose }: { p: Element; onclose: () => void } = $props()
  const gens = $derived([...personnesProposees(), ...salonsProposes(['send_messages', 'attach_files'])])
  let occupe = $state('')

  async function joindre(d: Destinataire) {
    occupe = d.cle
    try {
      const fichiers = [await fichierCree(p)]
      const { key, href } = await conversationAvec(d)
      app.fichiersAJoindre = { key, fichiers }
      onclose()
      router.go(href)
    } catch (e) {
      notify.error(e, 'La conversation n’a pas pu s’ouvrir')
    } finally {
      occupe = ''
    }
  }
</script>

<Modal title={p.genre === 'video' ? 'Envoyer la vidéo' : 'Envoyer l’image'} {onclose}>
  <p class="v-note">{p.genre === 'video' ? 'La vidéo sera jointe' : 'L’image sera jointe'} à la conversation. Rien ne part tant que tu n’envoies pas le message.</p>
  <ChoixDestinataire label="Envoyer à" placeholder="Une personne, un salon…" {gens} {occupe} introuvable="Personne ni salon à ce nom." onchoix={(d) => void joindre(d)} />
</Modal>
