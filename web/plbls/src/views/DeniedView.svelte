<script lang="ts">
  import { Icon, Bouton } from '@plbls/ui-svelte'
  import DemandeAcces from '../components/DemandeAcces.svelte'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { logout } from '../../../socle/lib/auth'

  const lecteur = app.lecteurSeul()
</script>

<main class="acces">
  <div class="acces-carte">
    <span class="acces-pastille att" aria-hidden="true"><Icon name="cadenas" size={22} /></span>
    <h1>Il te manque l'accès</h1>
    <p class="acces-texte">Ton compte est bien connecté, mais l'administrateur ne lui a pas encore ouvert Plbls.</p>
    <DemandeAcces onouvert={() => app.boot()} />
    {#if lecteur}<Bouton variante="contour" bloc onclick={() => app.ouvrirLecteur(lecteur)}>Ouvrir le lecteur {lecteur.nom}</Bouton>{/if}
    <Bouton variante="lien" class="acces-second" onclick={() => logout()}>Se déconnecter</Bouton>
  </div>
</main>
