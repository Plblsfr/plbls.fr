<script lang="ts">
  import { Attente, EtatVide } from '@plbls/ui-svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { requestAt } from '../../lib/api'
  import Menage from './Menage.svelte'
  import Proxy from './Proxy.svelte'
  import type { Serveur } from './serveur'

  const serveurs = new Lecture(() => requestAt<{ servers: Serveur[] }>('', 'GET', '/api/serveurs'), 'Coolify ne répond pas pour le moment.')
  void serveurs.lire()
  $effect(() => {
    const t = setInterval(() => void serveurs.lire(), 10_000)
    return () => clearInterval(t)
  })
</script>

{#if !serveurs.data}<Attente titre="Le serveur n’est pas disponible" texte="Lecture du serveur…" erreur={serveurs.erreur} reessayer={serveurs.lire} />
{:else}
  {#each serveurs.data.servers as s (s.uuid)}
    {@const nom = serveurs.data.servers.length > 1 ? s.name : ''}
    <div class="ad-duo">
    <Menage serveur={s} {nom} relire={serveurs.lire} />
    <Proxy serveur={s} {nom} relire={serveurs.lire} />
    </div>
  {:else}<EtatVide icone="boite">Aucun serveur dans Coolify.</EtatVide>{/each}
{/if}
