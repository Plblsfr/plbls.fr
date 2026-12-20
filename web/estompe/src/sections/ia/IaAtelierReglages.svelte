<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, Interrupteur, Progression, Segments, octets } from '@plbls/ui-svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { ESPACE_IA } from './ia'
  import { texteErreur } from './ia.svelte'
  import { CONTEXTES_ATELIER, FOURNISSEURS, ROLES, TOURS_ATELIER, basculerRole, changerEditeur, editeurDepuis, nomProjet, problemeRoles, type Role } from './atelier'
  import { atelier } from './atelier.svelte'

  let { onfermer }: { onfermer: () => void } = $props()
  let erreur = $state('')
  let cles = $state<Record<string, string>>({ ...atelier.cles })

  const locaux = $derived(atelier.locaux.length)
  const cloud = $derived(atelier.modelesPi.filter((m) => m.provider !== 'llama.cpp').length)

  const agir = (f: () => Promise<unknown>) => f().then(() => (erreur = ''), (e) => (erreur = texteErreur(e)))

  const roles = $derived(atelier.index.roles)
  const probleme = $derived(problemeRoles(roles, atelier.locaux.map((l) => l.valeur)))
  const editeurDe = (valeur: string) => [...roles.dev, ...roles.review, ...roles.controle].find((m) => m.modele === valeur)?.editeur ?? editeurDepuis(valeur)
  const aLeRole = (role: Role, valeur: string) => roles[role].some((m) => m.modele === valeur)
  const basculer = (role: Role, valeur: string) => agir(() => atelier.enregistrerIndex({ ...atelier.index, roles: basculerRole(roles, role, valeur, editeurDe(valeur)) }))
  const renommer = (valeur: string, editeur: string) => agir(() => atelier.enregistrerIndex({ ...atelier.index, roles: changerEditeur(roles, valeur, editeur.trim()) }))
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
    <h2>Mode orchestré</h2>
    <p class="ia-detail">Opus découpe le code en petites tâches. Les devs locaux (ou Haiku) les codent, une review locale d’un autre éditeur les relit, Sonnet les assemble, un modèle local lance les contrôles.</p>
    {#if probleme && atelier.locaux.length}<Alerte ton="info">{probleme}</Alerte>{/if}
    {#each atelier.locaux as l (l.valeur)}
      <div class="at-role">
        <div class="ia-ligne"><span class="v-ell" title={l.label}>{l.label}</span><input class="plbls-input at-editeur" aria-label="Éditeur de {l.label}" placeholder="Éditeur" value={editeurDe(l.valeur)} onchange={(e) => renommer(l.valeur, e.currentTarget.value)} /></div>
        <div class="at-roles">{#each ROLES as r (r.valeur)}<Interrupteur checked={aLeRole(r.valeur, l.valeur)} onchange={() => basculer(r.valeur, l.valeur)} classeTexte="v-note">{r.libelle}</Interrupteur>{/each}</div>
      </div>
    {/each}
    <div class="plbls-field">
      <span class="plbls-field__label">Tours de correction avant de revenir à Opus</span>
      <Segments label="Tours de correction" valeur={atelier.index.tours} onchange={(t) => agir(() => atelier.enregistrerIndex({ ...atelier.index, tours: t }))} options={TOURS_ATELIER.map((t) => ({ valeur: t, label: String(t) }))} />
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
  .at-role { display: flex; flex-direction: column; gap: 4px; padding: 6px 0; border-top: 1px solid var(--trait); }
  .at-editeur { max-width: 130px; }
  .at-roles { display: flex; gap: 12px; flex-wrap: wrap; }
</style>
