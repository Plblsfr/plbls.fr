<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import Logo from './components/Logo.svelte'
  import { seConnecter, seDeconnecter, type Refus } from './lib/porte'

  let { refus }: { refus: Refus } = $props()
</script>

<main class="ad-seul">
  <div class="ad-porte">
    <Logo taille={84} />
    {#if refus.code === 'second_factor'}
      <h1 class="ad-phrase">Protège ton compte avant d'entrer</h1>
      <p>D'ici, on peut redéployer les services et ouvrir les comptes. La double authentification est donc obligatoire pour les administrateurs. Active-la dans Plbls, puis reviens ici.</p>
      <div class="ad-rang">
        <a class="plbls-button" href="{refus.plbls}/#/parametres/account">Ouvrir mon compte dans Plbls</a>
        <Bouton variante="contour" onclick={() => location.reload()}>C'est fait</Bouton>
      </div>
    {:else if refus.code === 'not_admin'}
      <h1 class="ad-phrase">Ce compte n'administre pas Plbls</h1>
      <p>Tu es connecté avec le compte de {refus.nom || 'quelqu’un'}. Il faut le rôle administrateur pour entrer ici.</p>
      <div class="ad-rang">
        <Bouton onclick={() => seDeconnecter(refus.gateway, location.href)}>Changer de compte</Bouton>
        <a class="plbls-button plbls-button--discret" href={refus.plbls}>Retourner sur Plbls</a>
      </div>
    {:else}
      <h1 class="ad-phrase">Connecte-toi pour entrer</h1>
      <p>Tanière s'ouvre avec ton compte Plbls.</p>
      <div class="ad-rang"><Bouton onclick={() => seConnecter(refus.gateway)}>Se connecter</Bouton></div>
    {/if}
  </div>
</main>
