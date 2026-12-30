<script lang="ts">
  import { Bouton, Progression, confirmer } from '@plbls/ui-svelte'
  import { modeleDictee as modele } from '../lib/dictee.svelte'

  modele.lire()

  async function supprimer() {
    if (await confirmer({ titre: 'Supprimer la dictée de cet appareil ?', message: `${modele.poids} seront libérés. Il faudra la télécharger de nouveau pour dicter hors connexion ou dans l’IA locale.`, action: 'Supprimer', destructif: true })) void modele.supprimer()
  }
</script>

<section class="p-section">
  <h3 class="p-sec">Dictée sur cet appareil</h3>
  <div class="p-carte">
    <div class="p-ligne">
      <span class="p-grow">{modele.avancee ? `Téléchargement : ${modele.pourcent} %` : modele.installe ? `Installée (${modele.poids})` : 'Pas installée'}</span>
      {#if modele.avancee}<Bouton variante="contour" compact onclick={() => modele.annuler()}>Annuler</Bouton>
      {:else if modele.installe}<Bouton variante="contour" compact onclick={supprimer}>Supprimer</Bouton>
      {:else}<Bouton variante="contour" compact onclick={() => modele.installer()}>Télécharger ({modele.poids})</Bouton>{/if}
    </div>
    {#if modele.avancee}<Progression label="Téléchargement de la dictée" valeur={modele.pourcent} texte="{modele.pourcent} %" />{/if}
    <p class="v-note">Sert à dicter dans l’IA locale, et partout ailleurs quand le serveur ne répond pas. Ta voix ne quitte alors pas cet appareil.</p>
  </div>
</section>
