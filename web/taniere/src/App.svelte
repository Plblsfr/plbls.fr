<script lang="ts">
  import { Attente, ConfirmModal, ContextMenu } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { setUnauthorizedHandler } from '$apps/estompe/lib/api'
  import { messageOf } from '$socle/lib/ui'
  import { ApiError, requestAt } from './lib/api'
  import Coque from './Coque.svelte'
  import Porte from './Porte.svelte'
  import Verrou from './Verrou.svelte'
  import { dejaTente, seConnecter, type Refus } from './lib/porte'
  import { app, type Moi } from './lib/store.svelte'

  let refus = $state.raw<Refus | null>(null)
  let erreur = $state('')

  async function entrer() {
    erreur = ''
    try {
      app.moi = await requestAt<Moi>('', 'GET', '/api/moi', undefined, { discret: true })
      refus = null
      void app.lireNoms().catch(() => {})
    } catch (e) {
      if (!(e instanceof ApiError) || ![401, 403].includes(e.status)) { erreur = messageOf(e, 'Tanière ne répond pas pour le moment.'); return }
      if (app.moi && e.code === 'locked') return location.reload()
      app.moi = null
      if (e.code === 'unauthorized' && !dejaTente()) seConnecter(String(e.data.gateway))
      else refus = { code: e.code, gateway: String(e.data.gateway ?? ''), nom: String(e.data.name ?? ''), plbls: String(e.data.plbls ?? '') }
    }
  }
  onMount(() => {
    void entrer()
    setUnauthorizedHandler(() => void entrer())
    return () => setUnauthorizedHandler(null)
  })
</script>

{#if refus?.code === 'locked'}<Verrou {refus} onouvert={entrer} />
{:else if refus}<Porte {refus} />
{:else if app.moi}<Coque moi={app.moi} />
{:else}<main class="ad-seul"><Attente titre="Tanière ne s’ouvre pas" texte="Ouverture de Tanière…" {erreur} reessayer={entrer} /></main>{/if}
<ContextMenu />
<ConfirmModal />
