<script lang="ts">
  import ChoixDestinataire from '../../components/ChoixDestinataire.svelte'
  import { envoyerA, personnesProposees, salonsProposes, type Destinataire } from '../../lib/destinataires'
  import { notify } from '../../lib/ui'
  import { etiquetteBadge, lienBadge, type FilmBadge } from './badges'

  let { badge, onsent }: { badge: FilmBadge; onsent?: () => void } = $props()

  let occupe = $state('')
  const gens = $derived([...personnesProposees(), ...salonsProposes()])

  async function envoyer(d: Destinataire) {
    occupe = d.cle
    try {
      await envoyerA(d, `${etiquetteBadge(badge)} : ${badge.title}\n${lienBadge(badge)}`)
      notify.ok(`Badge envoyé à ${d.nom}.`)
      onsent?.()
    } catch (e) {
      notify.error(e, 'Le badge n’a pas pu être envoyé')
    } finally {
      occupe = ''
    }
  }
</script>

<ChoixDestinataire label="Envoyer à" placeholder="Une personne, un salon…" maxlength={60} {gens} {occupe} action="Envoyer" introuvable="Personne ni salon à ce nom." onchoix={(d) => void envoyer(d)} />
