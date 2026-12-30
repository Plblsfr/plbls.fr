<script lang="ts">
  import { Bouton, Etiquette, Segments, confirmer } from '@plbls/ui-svelte'
  import { platform } from '../../socle/lib/platform'
  import { hrefs } from '../../socle/lib/route.svelte'
  import { DELAIS_VERROU, ESPACE_IA, SANS_IMAGES, taille, type EtatMoteur, type Genre } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import { atelier } from './atelier.svelte'
  import { prefs } from '../../socle/lib/prefs.svelte'
  import IaErreur from './IaErreur.svelte'
  import IaTravaux from './IaTravaux.svelte'
  import IaVersionMoteur from './IaVersionMoteur.svelte'

  let erreur = $state('')
  const android = platform.id() === 'android'
  if (ia.etat?.outils) void atelier.charger().catch((e) => (erreur = texteErreur(e)))
  const occupe = $derived(ia.modeles.reduce((s, m) => s + m.taille, 0))
  const moteurs = $derived([
    { genre: 'texte' as Genre, nom: 'Moteur des discussions', role: 'Discuter, lire les photos et les fichiers', etat: ia.etat?.texte },
    { genre: 'images' as Genre, nom: 'Moteur des images et des vidéos', role: 'Créer et modifier des images, créer des vidéos', etat: ia.etat?.images },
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

<div class="ia-page">
  <IaErreur brut={erreur} />

  <section>
    <h2 class="side-title">Moteurs</h2>
    <ul class="ia-liste">
      {#each moteurs as m (m.genre)}
        <li>
          <div class="grow ia-infos"><strong>{m.nom}</strong><span class="v-note">{m.role}</span></div>
          {#if m.etat.installe}<Etiquette ton="ok">Installé</Etiquette>{:else if !ia.travaux.some((t) => t.id === `moteur-${m.genre}`)}<Bouton variante="contour" compact icone="telecharge" onclick={() => tenter(() => ia.installerMoteur(m.genre))}>Installer</Bouton>{/if}
        </li>
      {/each}
      {#if ia.etat?.strata?.disponible}
        <li>
          <div class="grow ia-infos"><strong>Strata (expérimental)</strong><span class="v-note">Pour les très gros modèles, à préparer dans la page Modèles</span></div>
          {#if ia.etat.strata.installe}<Etiquette ton="ok">Installé</Etiquette>{:else if !ia.travaux.some((t) => t.id === 'moteur-strata')}<Bouton variante="contour" compact icone="telecharge" onclick={() => tenter(() => ia.installerStrata())}>Installer</Bouton>{/if}
        </li>
      {/if}
    </ul>
    <IaTravaux prefixe="moteur-texte" />
    <IaTravaux prefixe="moteur-strata" />
    <IaTravaux prefixe="moteur-images" />
    <details class="ia-technique">
      <summary>Détails techniques</summary>
      <ul class="ia-points">
        {#each moteurs as m (m.genre)}<li>{m.nom} : {m.genre === 'texte' ? 'llama.cpp' : 'stable-diffusion.cpp'}{m.etat.version ? `, version ${m.etat.version}` : ''}{m.etat.version && m.etat.origine && m.etat.version !== m.etat.origine ? ` (livrée avec Plbls : ${m.etat.origine})` : ''}</li>{/each}
        {#if ia.etat?.strata?.version}<li>Strata, version {ia.etat.strata.version}</li>{/if}
        <li>Téléchargés depuis GitHub et vérifiés avec leur somme SHA-256.</li>
        <li>Ils tournent {android ? 'sur le processeur' : 'avec la carte graphique (Vulkan) quand elle est disponible'} et ne répondent qu’à Plbls.</li>
      </ul>
    </details>
  </section>

  {#if ia.etat?.texte.maj}
    <IaVersionMoteur />
  {:else}
    <p class="v-note">Sur cet appareil, le moteur des discussions se met à jour avec Plbls.</p>
  {/if}

  {#if ia.etat?.outils}
    <section>
      <div class="ia-titre"><h2 class="side-title">Atelier</h2><a class="v-note" href={hrefs.space(ESPACE_IA, 'atelier')}>Ouvrir l’Atelier</a></div>
      <ul class="ia-liste">
        <li>
          <div class="grow ia-infos"><strong>Pi</strong><span class="v-note">Écrit du code avec les IA de cet ordinateur ou en ligne{atelier.etat?.pi_version ? ` · version ${atelier.etat.pi_version}` : ''}</span></div>
          {#if atelier.etat?.pi}<Etiquette ton="ok">Installé</Etiquette>{:else if atelier.installation}<span class="v-note">Installation…</span>{:else if atelier.etat}<Bouton variante="contour" compact icone="telecharge" onclick={() => tenter(() => atelier.installer())}>Installer</Bouton>{/if}
        </li>
        <li>
          <div class="grow ia-infos"><strong>Claude Code</strong><span class="v-note">Le programme de cet ordinateur, connecté à ton abonnement</span></div>
          {#if atelier.etat}<Etiquette ton={atelier.etat.claude ? 'ok' : 'neutre'}>{atelier.etat.claude ? 'Trouvé' : 'Introuvable'}</Etiquette>{/if}
        </li>
      </ul>
      <p class="v-note">Avec une IA en ligne ou Claude Code, l’Atelier envoie des fichiers du dossier à leur fournisseur. Avec une IA de cet ordinateur, rien ne part. Le reste se règle avec le bouton Réglages de l’Atelier.</p>
    </section>
  {/if}

  <section>
    <div class="ia-titre"><h2 class="side-title">Modèles</h2><a class="v-note" href={hrefs.space(ESPACE_IA, 'modeles')}>Gérer les modèles</a></div>
    <p class="v-note">{ia.modeles.length} fichier{ia.modeles.length > 1 ? 's' : ''} sur cet appareil, {taille(occupe)} au total. Ils restent quand tu effaces tes données.</p>
  </section>

  <section>
    <h2 class="side-title">Données</h2>
    <p class="v-note">Discussions, images et vidéos sont chiffrées sur cet appareil avec le code PIN. Sans lui, elles sont illisibles : un PIN oublié ne se récupère pas.</p>
    <div class="ia-verrou"><span>Verrouiller l’IA quand tu ne t’en sers plus</span>
      <Segments options={DELAIS_VERROU.map(({ valeur, label }) => ({ valeur, label }))} valeur={ia.delaiVerrou} label="Verrouiller l’IA après" onchange={(v) => { prefs.iaVerrou = v; prefs.save(); ia.activite() }} />
    </div>
    <div class="ia-actions">
      <Bouton variante="contour" compact icone="cadenas" onclick={() => tenter(() => ia.demanderVerrou())}>Verrouiller maintenant</Bouton>
      <Bouton variante="contour" compact icone="corbeille" onclick={effacer}>Tout effacer…</Bouton>
    </div>
  </section>

  <section>
    <h2 class="side-title">Ce que fait l’IA locale</h2>
    <ul class="ia-points">
      <li>Discuter, avec une IA et une consigne permanente propres à chaque discussion.</li>
      <li>Lire les fichiers joints : texte, code, PDF, documents Word, et photos avec une IA qui sait les lire.</li>
      {#if ia.etat?.images.disponible}<li>Créer et modifier des images, créer des vidéos.</li>{/if}
      {#if ia.etat?.outils}<li>Chercher sur internet, sur DuckDuckGo, seulement si tu l’autorises : seuls les mots cherchés quittent l’appareil.</li>{/if}
      <li>Télécharger d’autres modèles{android ? '' : ', ou importer un fichier de l’ordinateur'}, avec une étiquette qui dit si l’appareil peut les faire tourner.</li>
      {#if ia.etat?.outils}<li>Écrire ou modifier du code dans un dossier de cet ordinateur, avec l’Atelier.</li>{/if}
      <li>Rien n’est envoyé au serveur de Plbls. Une image ou une vidéo ne part que si tu l’envoies toi-même à quelqu’un.</li>
      {#if !ia.etat?.images.disponible}<li>{SANS_IMAGES}</li>{/if}
    </ul>
  </section>
</div>

<style>
  .ia-page { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--espace-4); padding: var(--espace-4); max-width: 860px; width: 100%; box-sizing: border-box; margin: 0 auto; }
  .ia-page section { display: flex; flex-direction: column; gap: var(--espace-2); }
  .ia-titre { display: flex; align-items: center; gap: 8px; justify-content: space-between; min-width: 0; }
  .ia-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .ia-liste li { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; padding: 8px 4px; border-bottom: 1px solid var(--trait); min-width: 0; }
  .ia-infos { flex-basis: 200px; display: flex; flex-direction: column; min-width: 0; }
  .ia-verrou { display: flex; flex-direction: column; gap: 6px; }
  .ia-actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .ia-points { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 6px; color: var(--gris); }
</style>
