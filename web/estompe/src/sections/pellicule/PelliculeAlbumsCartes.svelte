<script lang="ts">
  import { Icon, pluriel } from '@plbls/ui-svelte'
  import PersonneCompte from '../../components/PersonneCompte.svelte'
  import { enumerer } from '../../lib/format'
  import { hrefs } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import type { Album } from './api'
  import PelliculeImage from './PelliculeImage.svelte'
  import { couverture } from './vues'

  let { albums }: { albums: Album[] } = $props()
</script>

<ul class="pel-albums">
  {#each albums as a (a.id)}
    {@const c = couverture(a)}
    <li>
      <a class="pel-album" href={hrefs.pellicule('album', a.id)}>
        <span class="pel-album-couv">
          {#if c}<PelliculeImage media={c} />
          {:else}<span class="pel-album-vide"><Icon name="image" size={32} />{#if a.role !== 'read'}<small>Ajoute des photos</small>{/if}</span>{/if}
        </span>
        <strong class="v-ell">{a.name}</strong>
        <small>{pluriel(a.count, 'élément')}</small>
        {#if a.role !== 'owner'}<small class="pel-album-gens">de <PersonneCompte sub={a.owner} nom={a.owner_name || 'quelqu’un'} /></small>
        {:else if a.shared_with?.length}<small class="v-ell">partagé avec {enumerer(a.shared_with.map((p) => app.nomDuCompte(p.account, p.name || 'quelqu’un')))}</small>{/if}
      </a>
    </li>
  {/each}
</ul>
