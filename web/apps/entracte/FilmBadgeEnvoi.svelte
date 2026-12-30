<script lang="ts">
  import { messagerie, type Destinataire } from '../../socle/messagerie'
  import { notify } from '../../socle/lib/ui'
  import { etiquetteBadge, lienBadge, type FilmBadge } from './badges'

  let { badge, onsent }: { badge: FilmBadge; onsent?: () => void } = $props()

  const m = messagerie()
  let occupe = $state('')
  const gens = $derived(m ? [...m.personnes(), ...m.salons()] : [])

  async function envoyer(d: Destinataire) {
    occupe = d.cle
    try {
      await m!.envoyer(d, `${etiquetteBadge(badge)} : ${badge.title}\n${lienBadge(badge)}`)
      notify.ok(`Badge envoyé à ${d.nom}.`)
      onsent?.()
    } catch (e) {
      notify.error(e, 'Le badge n’a pas pu être envoyé')
    } finally {
      occupe = ''
    }
  }
</script>

{#if m}<m.ChoixDestinataire label="Envoyer à" placeholder="Une personne, un salon…" maxlength={60} {gens} {occupe} action="Envoyer" introuvable="Personne ni salon à ce nom." onchoix={(d) => void envoyer(d)} />{/if}
