<script lang="ts">
  import Icone from './Icone.svelte'
  import EtatConsole from './EtatConsole.svelte'
  import type { SessionConsole } from '../lib/session.svelte'

  let { session }: { session: SessionConsole } = $props()
  let saisie = $state('')
  let champ = $state<HTMLInputElement>()

  $effect(() => { champ?.focus() })

  async function envoyer(e: SubmitEvent) {
    e.preventDefault()
    if (await session.connecter(saisie)) saisie = ''
  }
</script>

<main class="qc-ecran">
  <section class="qc-carte" aria-labelledby="qc-connexion-titre">
    <p class="qc-marque"><Icone name="boite" size={20} /> Console Quai</p>
    <h1 id="qc-connexion-titre" class="v-titre">Connexion</h1>
    <p>Console de secours, servie par Quai lui-même : elle marche sans Estompe, gateway, Keycloak ni aegis, en accès direct seulement.</p>
    <ol class="qc-etapes">
      <li>Ouvrir un tunnel SSH : <code class="v-mono">ssh -L 7420:127.0.0.1:7420 &lt;vps&gt;</code></li>
      <li>Créer un jeton sur l’hôte : <code class="v-mono">sudo quai console jeton /etc/quai/console.hash</code></li>
      <li>Le coller ci-dessous ; il reste dans cet onglet seulement.</li>
    </ol>
    {#if session.statut}<EtatConsole statut={session.statut} />{:else if session.erreurStatut}<p class="v-note">{session.erreurStatut}</p>{/if}
    <form class="qc-formulaire" onsubmit={envoyer}>
      <div class="plbls-field">
        <label class="plbls-field__label" for="qc-jeton">Jeton de console</label>
        <input id="qc-jeton" class="plbls-input v-mono" type="password" autocomplete="off" spellcheck="false" placeholder="qc_…" required bind:value={saisie} bind:this={champ} aria-invalid={session.erreur ? 'true' : undefined} aria-describedby={session.erreur ? 'qc-erreur' : undefined} />
      </div>
      {#if session.erreur}<p id="qc-erreur" class="plbls-alert plbls-alert--erreur" role="alert"><span class="plbls-alert__corps">{session.erreur}</span></p>{/if}
      <div class="qc-actions">
        <button class="plbls-button" type="submit" disabled={session.enCours}>{session.enCours ? 'Vérification…' : 'Se connecter'}</button>
      </div>
    </form>
  </section>
</main>
