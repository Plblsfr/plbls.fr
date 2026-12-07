<script lang="ts">
  import { Icon, Bouton } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { logout } from '../lib/auth'
</script>

<div class="acces">
  <div class="acces-carte">
    <span class="acces-pastille att" aria-hidden="true"><Icon name="cadenas" size={22} /></span>
    <h1>Accès non accordé</h1>
    <p class="acces-texte">Ton compte est connecté, mais il n'a pas la permission d'utiliser Estompe. Demande à l'administrateur de te l'accorder, puis réessaie.</p>
    <Bouton bloc onclick={() => app.boot()}><Icon name="actualise" size={18} />Réessayer</Bouton>
    <Bouton variante="lien" class="acces-second" onclick={() => logout()}>Se déconnecter</Bouton>
  </div>
</div>
