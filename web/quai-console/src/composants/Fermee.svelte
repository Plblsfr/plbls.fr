<script lang="ts">
  import Icone from './Icone.svelte'
  import EtatConsole from './EtatConsole.svelte'
  import type { SessionConsole } from '../lib/session.svelte'

  let { session }: { session: SessionConsole } = $props()
  const statut = $derived(session.statut)
  const estompe = $derived(statut?.estompe ?? null)
</script>

<main class="qc-ecran">
  <section class="qc-carte" aria-labelledby="qc-fermee-titre">
    <p class="qc-marque"><Icone name="boite" size={20} /> Console Quai</p>
    <h1 id="qc-fermee-titre" class="v-titre">{statut ? 'Console fermée' : 'Quai injoignable'}</h1>
    {#if statut}
      <EtatConsole {statut} />
      {#if statut.reason === 'disabled'}
        <p class="v-note">La console est désactivée par <code class="v-mono">QUAI_CONSOLE_TOKEN_FILE=off</code> : retirez ce réglage de la configuration de Quai pour l’utiliser.</p>
      {:else}
        <p>Quai se pilote depuis Estompe, section Quai{estompe ? ' : ' : '.'}{#if estompe}<a href="{estompe}/#/quai" rel="noreferrer">{estompe}</a>.{/if}</p>
        <p>Pour l’ouvrir quand même (panne d’Estompe, de la gateway ou de Keycloak), sur l’hôte :</p>
        <pre class="qc-commande v-mono">sudo quai console ouvrir --duree 1h</pre>
        <p class="v-note">La console se rouvre d’elle-même dès que la gateway ou aegis ne répond plus. Cette page se met à jour toutes les 15 secondes.</p>
      {/if}
    {:else}
      <p class="qc-message">{session.erreurStatut}</p>
      <pre class="qc-commande v-mono">ssh -L 7420:127.0.0.1:7420 &lt;vps&gt;</pre>
    {/if}
    <div class="qc-actions">
      <button class="plbls-button plbls-button--contour" onclick={() => void session.relire()}><Icone name="actualise" size={16} /> Réessayer</button>
    </div>
  </section>
</main>
