<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { router, hrefs } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'
  import type { OngletsService } from '../lib/ongletsservice'
  import { collection } from '../sections/sillon/sillon.svelte'

  let { service }: { service: OngletsService } = $props()

  const route = $derived(router.current)
  const playlist = (id?: string) => route.name === 'musique' && (id ? route.section === 'playlist' && route.id === id : route.section === 'likes')
  const creerPlaylist = () => void collection.creer().then((p) => { if (p) router.go(hrefs.musique('playlist', p.id)) })
</script>

<div class="side-head"><h2 class="v-ell">{service.titre}</h2></div>
<nav class="side-list" aria-label={service.titre}>
  {#each service.liens as l (l.href)}
    <a class="nav-item" class:active={l.actif} href={l.href} aria-current={l.actif ? 'page' : undefined}>
      <span class="grow v-ell">{l.label}</span>
      {#if l.alerte && l.compte}<span class="pip" aria-label="{l.compte} en attente">{l.compte > 99 ? '99+' : l.compte}</span>
      {:else if l.compte}<span class="v-mono v-mute">{l.compte}</span>{/if}
      {#if l.nouveau}<span class="sab-pip" role="img" aria-label={l.nouveau}></span>{/if}
    </a>
  {/each}
  {#if route.name === 'musique' && app.musique}
    <div class="side-title">Playlists</div>
    <a class="nav-item" class:active={playlist()} href={hrefs.musique('likes')} aria-current={playlist() ? 'page' : undefined}><Icon name="coeurplein" size={16} /><span class="grow v-ell">Titres likés</span></a>
    {#each collection.playlists as p (p.id)}
      <a class="nav-item" class:active={playlist(p.id)} href={hrefs.musique('playlist', p.id)} aria-current={playlist(p.id) ? 'page' : undefined}><span class="grow v-ell">{p.name}</span></a>
    {/each}
    <button class="nav-item" onclick={creerPlaylist}><Icon name="plus" size={16} /><span class="grow v-ell">Nouvelle playlist</span></button>
  {/if}
</nav>
