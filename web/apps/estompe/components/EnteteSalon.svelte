<script lang="ts">
  import { BoutonIcone, menuFrom } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { phraseVocal } from '../../../socle/lib/format'
  import { isVoiceKind, type ConvKey } from '../lib/types'
  import { openSearch } from '../lib/search.svelte'
  import { openProfile } from '../lib/profile.svelte'
  import { marge } from '../lib/marge.svelte'
  import { choixNotifs, entreeNotifs, niveauNotifs } from '../lib/notifs'
  import Avatar from './Avatar.svelte'
  import ServerIcon from './ServerIcon.svelte'

  let { convKey, title, sujet = '', onmenu }: { convKey: ConvKey; title: string; sujet?: string; onmenu: () => void } = $props()

  const serveur = $derived(convKey.startsWith('c:') ? app.channel(convKey.slice(2))?.server : undefined)
  const detail = $derived(serveur ? app.details[serveur.id] : undefined)
  const autre = $derived(app.dms.find((d) => `d:${d.id}` === convKey)?.other)
  const presents = $derived(detail?.members.filter((m) => app.presenceOf(m.id) !== 'off').length ?? 0)
  const vocal = $derived(phraseVocal((detail?.channels ?? []).filter((c) => isVoiceKind(c.kind)).map((c) => ({ nom: c.name, pseudos: (app.voice[c.id] ?? []).map((p) => app.nomDe(p.user_id, p.pseudo, serveur?.id)) }))))
  const epingles = $derived(marge.visible && marge.onglet === 'epingles')
  const muet = $derived(niveauNotifs(convKey) === 'none')
  const ouvrir = () => (autre ? openProfile(autre.id) : marge.visible && marge.onglet === 'membres' ? marge.fermer() : marge.montrer('membres'))
</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" nonLus={app.totalNotifs} class="burger" onclick={onmenu} />
  {#if detail}<ServerIcon server={detail.server} />{:else if autre}<Avatar pseudo={autre.pseudo} userId={autre.id} size="sm" status={app.presenceOf(autre.id)} />{/if}
  <div class="main-head-t main-head-t--etat main-head-salon">
    <h1 class="v-ell"><button class="main-head-ouvre v-ell" onclick={ouvrir} title={autre ? 'Voir la fiche' : sujet || 'Voir le salon et ses membres'}>{autre ? '@' : '#'} {title}</button></h1>
    {#if detail}<span class="main-head-sujet v-ell">{detail.server.name} · <span class="main-head-enligne">{presents} en ligne</span>{vocal ? ` · ${vocal}` : ''}{sujet ? ` · ${sujet}` : ''}</span>{/if}
  </div>
  <div class="main-head-actions">
    <BoutonIcone icone="cherche" label="Rechercher" raccourci="Ctrl+K" onclick={openSearch} />
    <BoutonIcone icone="pin" label="Messages épinglés" class="main-head-large" onclick={() => marge.basculerEpingles()} actif={epingles} />
    {#if detail}<BoutonIcone icone="gens" label={marge.visible ? 'Masquer le panneau' : 'Afficher le panneau'} raccourci="Ctrl+." class="main-head-large" onclick={() => marge.basculer()} actif={marge.visible && !epingles} />{/if}
    <BoutonIcone icone={muet ? 'clocheoff' : 'cloche'} label="Notifications" titre={muet ? 'Notifications : rien' : 'Notifications'} class="main-head-large" aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, choixNotifs(convKey))} />
    <BoutonIcone icone="more" label="Plus d'actions" class="main-head-etroit" aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, [
      ...(detail ? [{ label: 'Membres', run: () => marge.montrer('membres') }] : []),
      { label: 'Messages épinglés', run: () => marge.montrer('epingles') },
      ...entreeNotifs(convKey),
    ])} />
  </div>
</header>
