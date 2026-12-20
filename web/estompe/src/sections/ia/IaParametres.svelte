<script lang="ts">
  import { Alerte, BoutonIcone, Bouton, Etiquette, confirmer } from '@plbls/ui-svelte'
  import { platform } from '../../lib/platform'
  import { hrefs } from '../../lib/route.svelte'
  import { ESPACE_IA, taille, type EtatMoteur, type Genre } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import { atelier } from './atelier.svelte'
  import IaTravaux from './IaTravaux.svelte'
  import IaVersionMoteur from './IaVersionMoteur.svelte'

  let { onmenu }: { onmenu: () => void } = $props()
  let erreur = $state('')
  const android = platform.id() === 'android'
  if (ia.etat?.outils) void atelier.charger().catch((e) => (erreur = texteErreur(e)))
  const occupe = $derived(ia.modeles.reduce((s, m) => s + m.taille, 0))
  const moteurs = $derived([
    { genre: 'texte' as Genre, nom: 'llama.cpp', role: 'Discussions et lecture des images jointes', etat: ia.etat?.texte },
    { genre: 'images' as Genre, nom: 'stable-diffusion.cpp', role: 'Création et retouche d’images, vidéos', etat: ia.etat?.images },
  ].filter((m): m is { genre: Genre; nom: string; role: string; etat: EtatMoteur } => !!m.etat?.disponible))

  async function tenter(f: () => Promise<unknown>) {
    erreur = ''
    try {
      await f()
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  async function effacer() {
    if (await confirmer({ titre: 'Tout effacer', message: 'Effacer définitivement les discussions, images et vidéos de l’espace IA, puis choisir un nouveau code PIN ? Les modèles téléchargés et les moteurs sont gardés.', action: 'Tout effacer', destructif: true })) await tenter(() => ia.effacer())
  }
</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t"><h1 class="v-ell">Paramètres</h1></div>
</header>

<div class="ia-page">
  {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}

  <section>
    <h2 class="side-title">Moteurs</h2>
    <ul class="ia-liste">
      {#each moteurs as m (m.genre)}
        <li>
          <div class="grow ia-infos"><strong>{m.nom}</strong><span class="v-note">{m.role}{m.etat.version ? ` · version ${m.etat.version}` : ''}{m.etat.version && m.etat.origine && m.etat.version !== m.etat.origine ? ` (livrée avec Plbls : ${m.etat.origine})` : ''}</span></div>
          {#if m.etat.installe}<Etiquette ton="ok">Installé</Etiquette>{:else if !ia.travaux.some((t) => t.id === `moteur-${m.genre}`)}<Bouton variante="contour" compact icone="telecharge" onclick={() => tenter(() => ia.installerMoteur(m.genre))}>Installer</Bouton>{/if}
        </li>
      {/each}
      {#if ia.etat?.strata?.disponible}
        <li>
          <div class="grow ia-infos"><strong>Strata (expérimental)</strong><span class="v-note">Gros modèles MoE, préparés depuis la page Modèles{ia.etat.strata.version ? ` · version ${ia.etat.strata.version}` : ''}</span></div>
          {#if ia.etat.strata.installe}<Etiquette ton="ok">Installé</Etiquette>{:else if !ia.travaux.some((t) => t.id === 'moteur-strata')}<Bouton variante="contour" compact icone="telecharge" onclick={() => tenter(() => ia.installerStrata())}>Installer</Bouton>{/if}
        </li>
      {/if}
    </ul>
    <IaTravaux prefixe="moteur-texte" />
    <IaTravaux prefixe="moteur-strata" />
    <IaTravaux prefixe="moteur-images" />
    <p class="v-note">Moteurs officiels téléchargés depuis GitHub et vérifiés avec leur somme SHA-256. Ils tournent sur cet appareil, {android ? 'sur le processeur' : 'avec la carte graphique (Vulkan) quand elle est disponible'}, et ne sont joignables que par Plbls.</p>
  </section>

  {#if ia.etat?.texte.maj}
    <IaVersionMoteur />
  {:else}
    <p class="v-note">Sur cet appareil, llama.cpp suit les mises à jour de Plbls : chaque version de l’app apporte la version du moteur avec laquelle elle a été vérifiée.</p>
  {/if}

  {#if ia.etat?.outils}
    <section>
      <div class="ia-titre"><h2 class="side-title">Atelier</h2><a class="v-note" href={hrefs.space(ESPACE_IA, 'atelier')}>Ouvrir l’Atelier</a></div>
      <ul class="ia-liste">
        <li>
          <div class="grow ia-infos"><strong>Pi</strong><span class="v-note">Agent de code avec les modèles locaux ou en ligne{atelier.etat?.pi_version ? ` · version ${atelier.etat.pi_version}` : ''}</span></div>
          {#if atelier.etat?.pi}<Etiquette ton="ok">Installé</Etiquette>{:else if atelier.installation}<span class="v-note">Installation…</span>{:else if atelier.etat}<Bouton variante="contour" compact icone="telecharge" onclick={() => tenter(() => atelier.installer())}>Installer</Bouton>{/if}
        </li>
        <li>
          <div class="grow ia-infos"><strong>Claude Code</strong><span class="v-note">La commande claude de cet ordinateur, connectée à ton abonnement</span></div>
          {#if atelier.etat}<Etiquette ton={atelier.etat.claude ? 'ok' : 'neutre'}>{atelier.etat.claude ? 'Trouvé' : 'Introuvable'}</Etiquette>{/if}
        </li>
      </ul>
      <p class="v-note">Node.js et Pi sont téléchargés dans les dossiers de Plbls. Clés des fournisseurs, contexte des modèles locaux et projets : bouton Réglages en haut de l’Atelier.</p>
    </section>
  {/if}

  <section>
    <div class="ia-titre"><h2 class="side-title">Modèles</h2><a class="v-note" href={hrefs.space(ESPACE_IA, 'modeles')}>Gérer les modèles</a></div>
    <p class="v-note">{ia.modeles.length} fichier{ia.modeles.length > 1 ? 's' : ''} sur cet appareil, {taille(occupe)} au total. Les modèles ne sont pas chiffrés et restent quand on efface l’espace.</p>
  </section>

  <section>
    <h2 class="side-title">Données</h2>
    <p class="v-note">Discussions, images et vidéos sont chiffrées sur cet appareil avec le code PIN. Sans lui, elles sont illisibles : un PIN oublié ne se récupère pas.</p>
    <div class="ia-actions">
      <Bouton variante="contour" compact icone="cadenas" onclick={() => tenter(() => ia.verrouiller())}>Verrouiller maintenant</Bouton>
      <Bouton variante="contour" compact icone="corbeille" onclick={effacer}>Tout effacer…</Bouton>
    </div>
  </section>

  <section>
    <h2 class="side-title">Ce que fait l’IA locale</h2>
    <ul class="ia-points">
      <li>Discuter avec un modèle de langage, avec un modèle, un prompt système, une température et une taille de contexte propres à chaque discussion.</li>
      <li>Lire les fichiers joints : texte, code, PDF, documents Word, et images avec un modèle de vision (fichier mmproj).</li>
      {#if ia.etat?.images.disponible}<li>Créer et retoucher des images, générer des vidéos (Wan 2.2), sur la carte graphique.</li>{/if}
      <li>Chercher sur internet (DuckDuckGo) seulement si tu l’autorises dans la discussion : seule la recherche quitte l’appareil.</li>
      <li>Rechercher et télécharger des modèles sur Hugging Face{android ? '' : ', ou importer un fichier de l’ordinateur'}, avec une étiquette qui dit si l’appareil peut les faire tourner.</li>
      {#if ia.etat?.outils}<li>Atelier : sessions d’agent de code (Pi ou Claude Code) sur un dossier de projet, avec les modèles locaux ou en ligne.</li>{/if}
      <li>Rien n’est envoyé au serveur de Plbls et rien de ce que produit l’IA ne se partage.</li>
    </ul>
  </section>
</div>

<style>
  .ia-page { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--espace-4); padding: var(--espace-4); max-width: 860px; width: 100%; box-sizing: border-box; margin: 0 auto; }
  .ia-page section { display: flex; flex-direction: column; gap: var(--espace-2); }
  .ia-titre { display: flex; align-items: center; gap: 8px; justify-content: space-between; min-width: 0; }
  .ia-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .ia-liste li { display: flex; align-items: center; gap: 10px; padding: 8px 4px; border-bottom: 1px solid var(--trait); min-width: 0; }
  .ia-infos { display: flex; flex-direction: column; min-width: 0; }
  .ia-actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .ia-points { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 6px; color: var(--gris); }
</style>
