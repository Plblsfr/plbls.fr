<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import Deverrouiller from './components/Deverrouiller.svelte'
  import Logo from './components/Logo.svelte'
  import { dansLAppli } from './lib/appli'
  import { seDeconnecter, type Refus } from './lib/porte'

  let { refus, empreinte, onouvert }: { refus: Refus; empreinte: boolean; onouvert: () => Promise<void> } = $props()
</script>

<main class="ad-seul">
  <div class="ad-porte">
    <Logo taille={84} />
    <h1 class="ad-phrase">Tanière est verrouillée</h1>
    <Deverrouiller nom={refus.nom} {empreinte} {onouvert} />
    <details>
      <summary>Téléphone ou clé d'accès perdus ?</summary>
      <p>Déconnecte-toi, puis reconnecte-toi à Plbls avec un code de secours. Dans les dix minutes, ouvre <a href="{refus.plbls}/#/parametres/account">ton compte</a>, retire la double authentification et active-la sur ton nouveau téléphone.</p>
    </details>
    <Bouton variante="discret" compact onclick={() => seDeconnecter(refus.gateway, dansLAppli() ? location.origin : refus.plbls)}>Se déconnecter</Bouton>
  </div>
</main>
