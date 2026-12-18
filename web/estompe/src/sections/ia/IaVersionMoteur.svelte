<script lang="ts">
  import { Alerte, Bouton, confirmer } from '@plbls/ui-svelte'
  import { taille, type Publication } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import IaTravaux from './IaTravaux.svelte'

  const m = $derived(ia.etat?.texte)
  const modifie = $derived(!!m?.version && m.version !== m.origine)
  const enCours = $derived(ia.travaux.some((t) => t.id === 'moteur-texte-maj'))
  let publication = $state<Publication | null>(null)
  let erreur = $state('')
  let cherche = $state(false)

  async function tenter(f: () => Promise<unknown>) {
    erreur = ''
    try {
      await f()
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  const verifier = () => tenter(async () => {
    cherche = true
    try {
      publication = await ia.verifierMoteur()
    } finally {
      cherche = false
    }
  })

  const installer = () => tenter(async () => {
    await ia.mettreAJourMoteur()
    publication = null
  })

  async function revenir() {
    if (await confirmer({ titre: 'Revenir à la version d’origine', message: `Supprimer llama.cpp ${m?.version} et revenir à ${m?.origine}, la version livrée avec Plbls ?`, action: 'Revenir' })) await tenter(() => ia.revenirMoteur())
  }
</script>

{#if m?.maj && m.installe}
  <section>
    <div class="ia-titre">
      <h2 class="side-title">Mise à jour de llama.cpp</h2>
      <span class="v-note">llama.cpp {m.version}{modifie ? ' (mis à jour)' : ' (version d’origine)'}</span>
    </div>
    <div class="ia-actions">
      <Bouton variante="contour" compact icone="actualise" occupe={cherche} disabled={enCours} onclick={verifier}>Rechercher une mise à jour</Bouton>
      {#if publication && publication.version !== m.version && !enCours}
        <Bouton compact icone="telecharge" onclick={installer}>Installer {publication.version}{publication.taille ? ` (${taille(publication.taille)})` : ''}</Bouton>
      {/if}
      {#if modifie && !enCours}<Bouton variante="discret" compact onclick={revenir}>Revenir à {m.origine}</Bouton>{/if}
    </div>
    {#if publication && publication.version === m.version}<p class="v-note">llama.cpp est à jour.</p>{/if}
    <IaTravaux prefixe="moteur-texte-maj" />
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    <p class="v-note">La dernière publication officielle de llama.cpp (build Vulkan) est téléchargée depuis GitHub et vérifiée avec la somme SHA-256 qu’y publie GitHub. Les nouveaux modèles (Qwen4…) demandent souvent une version récente. Si un modèle ne se charge plus, reviens à la version d’origine.</p>
  </section>
{/if}

<style>
  .ia-actions { display: flex; flex-wrap: wrap; gap: 8px; }
</style>
