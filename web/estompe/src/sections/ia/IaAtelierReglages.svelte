<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, Progression, Segments, octets } from '@plbls/ui-svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { ESPACE_IA } from './ia'
  import { texteErreur } from './ia.svelte'
  import { CONTEXTES_ATELIER, FOURNISSEURS, nomProjet } from './atelier'
  import { atelier } from './atelier.svelte'

  let { onfermer }: { onfermer: () => void } = $props()
  let erreur = $state('')
  let cles = $state<Record<string, string>>({ ...atelier.cles })

  const locaux = $derived(atelier.locaux.length)
  const cloud = $derived(atelier.modelesPi.filter((m) => m.provider !== 'llama.cpp').length)

  const agir = (f: () => Promise<unknown>) => f().then(() => (erreur = ''), (e) => (erreur = texteErreur(e)))
</script>

<aside class="ia-panneau at-reglages" aria-label="Réglages de l’Atelier">
  <div class="ia-ligne"><h2 class="at-titre-panneau">Réglages de l’Atelier</h2><BoutonIcone icone="x" taille="sm" label="Fermer les réglages" onclick={onfermer} /></div>
  {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}

  <section>
    <h2>Moteurs</h2>
    <div class="ia-ligne"><span>Pi</span><span>{atelier.etat?.pi ? `installé (${atelier.etat.pi_version}, little-coder ${atelier.etat.renfort_version})` : 'non installé'}</span></div>
    {#if atelier.installation}
      <Progression label="Installation de Pi" valeur={atelier.installation.recu} max={atelier.installation.total ?? 1} indetermine={!atelier.installation.total || atelier.installation.recu >= atelier.installation.total} />
      <span class="v-note">{atelier.installation.total && atelier.installation.recu < atelier.installation.total ? `Node.js : ${octets(atelier.installation.recu)} sur ${octets(atelier.installation.total)}` : 'Installation de Pi…'}</span>
    {:else if !atelier.etat?.pi}
      <Bouton compact icone="telecharge" onclick={() => agir(() => atelier.installer())}>Installer Pi</Bouton>
      <span class="v-note">Node.js et Pi sont téléchargés dans les dossiers d’Estompe, rien d’autre n’est modifié sur l’ordinateur.</span>
    {/if}
    <div class="ia-ligne"><span>Claude Code</span><span>{atelier.etat?.claude ?? 'introuvable'}</span></div>
    {#if !atelier.etat?.claude}<span class="v-note">Installe Claude Code, puis lance une fois <code>claude</code> dans un terminal pour te connecter avec ton abonnement.</span>{/if}
  </section>

  <section>
    <h2>Modèles locaux</h2>
    <p class="ia-detail">{locaux ? `${locaux} modèle${locaux > 1 ? 's' : ''} de texte, tous disponibles dans Pi et chargés à la demande.` : 'Aucun modèle de texte installé.'}{atelier.etat && !atelier.etat.moteur_texte ? ' Le moteur llama.cpp n’est pas installé.' : ''}</p>
    <Bouton variante="contour" compact icone="telecharge" onclick={() => router.go(hrefs.space(ESPACE_IA, 'modeles'))}>Installer ou régler des modèles</Bouton>
    <div class="plbls-field">
      <span class="plbls-field__label">Contexte des modèles locaux</span>
      <Segments label="Contexte des modèles locaux" valeur={atelier.index.contexte} onchange={(c) => agir(() => atelier.enregistrerIndex({ ...atelier.index, contexte: c }))} options={CONTEXTES_ATELIER.map((c) => ({ valeur: c, label: `${c / 1024}k`, titre: `${c.toLocaleString('fr-FR')} jetons` }))} />
      <span class="v-note">Un agent de code a besoin d’au moins 32 768 jetons. Les couches sur la carte graphique, le cache et les experts se règlent par modèle dans une discussion.</span>
    </div>
  </section>

  <section>
    <h2>Fournisseurs (Pi)</h2>
    <p class="ia-detail">Clés API gardées chiffrées dans le coffre et données à Pi au lancement. {cloud ? `${cloud} modèle${cloud > 1 ? 's' : ''} en ligne disponible${cloud > 1 ? 's' : ''}.` : ''}</p>
    {#each FOURNISSEURS as f (f.variable)}
      <div class="plbls-field">
        <label class="plbls-field__label" for="at-cle-{f.variable}">{f.nom}</label>
        <input id="at-cle-{f.variable}" class="plbls-input" type="password" autocomplete="off" spellcheck="false" placeholder={f.variable} bind:value={cles[f.variable]} onchange={() => agir(() => atelier.enregistrerCles({ ...cles }))} />
      </div>
    {/each}
    {#if atelier.sondage.erreur}<Alerte ton="danger">{atelier.sondage.erreur}</Alerte>{/if}
    <Bouton variante="discret" compact icone="actualise" occupe={atelier.sondage.en} disabled={!atelier.etat?.pi} onclick={() => atelier.sonder()}>Actualiser la liste des modèles</Bouton>
  </section>

  {#if atelier.index.projets.length}
    <section>
      <h2>Projets</h2>
      {#each atelier.index.projets as p (p)}
        <div class="ia-ligne"><span class="v-ell" title={p}>{nomProjet(p)}</span><BoutonIcone icone="x" taille="sm" label="Retirer {nomProjet(p)}" onclick={() => agir(() => atelier.retirerProjet(p))} /></div>
      {/each}
    </section>
  {/if}
</aside>

<style>
  .at-reglages { display: flex; }
  .at-titre-panneau { font-size: 14px !important; color: var(--encre) !important; }
  code { font-size: 12px; }
</style>
