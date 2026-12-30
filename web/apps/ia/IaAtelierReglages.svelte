<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, Interrupteur, Progression, Segments, octets } from '@plbls/ui-svelte'
  import { hrefs, router } from '../../socle/lib/route.svelte'
  import { ESPACE_IA } from './ia'
  import { texteErreur } from './ia.svelte'
  import { CONTEXTES_ATELIER, FOURNISSEURS, ROLES, TOURS_ATELIER, basculerRole, changerEditeur, editeurDepuis, nomProjet, problemeRoles, type Role } from './atelier'
  import { atelier } from './atelier.svelte'
  import IaErreur from './IaErreur.svelte'
  import IaPanneau from './IaPanneau.svelte'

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

<IaPanneau titre="Réglages de l’Atelier" {onfermer}>
  <IaErreur brut={erreur} />

  <section>
    <h3>Programmes</h3>
    <div class="ia-ligne"><span>Pi</span><span>{atelier.etat?.pi ? 'installé' : 'non installé'}</span></div>
    {#if atelier.installation}
      <Progression label="Installation de Pi" valeur={atelier.installation.recu} max={atelier.installation.total ?? 1} indetermine={!atelier.installation.total || atelier.installation.recu >= atelier.installation.total} />
      <span class="v-note">{atelier.installation.total && atelier.installation.recu < atelier.installation.total ? `${octets(atelier.installation.recu)} sur ${octets(atelier.installation.total)}` : 'Installation de Pi…'}</span>
    {:else if !atelier.etat?.pi}
      <Bouton compact icone="telecharge" onclick={() => agir(() => atelier.installer())}>Installer Pi</Bouton>
      <span class="v-note">Gratuit. Il s’installe dans les dossiers de Plbls, rien d’autre ne change sur l’ordinateur.</span>
    {/if}
    <div class="ia-ligne"><span>Claude Code</span><span>{atelier.etat?.claude ?? 'introuvable'}</span></div>
    {#if !atelier.etat?.claude}<span class="v-note">Installe Claude Code, puis ouvre-le une fois pour te connecter avec ton abonnement.</span>{/if}
  </section>

  <section>
    <h3>Modèles locaux</h3>
    <p class="ia-detail">{locaux ? `${locaux} modèle${locaux > 1 ? 's' : ''} pour discuter, utilisable${locaux > 1 ? 's' : ''} dans l’Atelier.` : 'Aucun modèle pour discuter sur cet ordinateur.'}{atelier.etat && !atelier.etat.moteur_texte ? ' Le moteur des discussions n’est pas installé.' : ''}</p>
    <Bouton variante="contour" compact icone="telecharge" onclick={() => router.go(hrefs.space(ESPACE_IA, 'modeles'))}>Installer ou régler des modèles</Bouton>
  </section>

  <section>
    <h3>En équipe</h3>
    <p class="ia-detail">Claude découpe le travail en petites tâches. Les IA de cet ordinateur écrivent le code, une autre le relit, une autre vérifie. Choisis qui fait quoi.</p>
    {#if probleme && atelier.locaux.length}<Alerte ton="info">{probleme}</Alerte>{/if}
    {#each atelier.locaux as l (l.valeur)}
      <div class="at-role">
        <div class="ia-ligne"><span class="v-ell" title={l.label}>{l.label}</span><input class="plbls-input at-editeur" aria-label="Éditeur de {l.label}" placeholder="Éditeur" value={editeurDe(l.valeur)} onchange={(e) => renommer(l.valeur, e.currentTarget.value)} /></div>
        <div class="at-roles">{#each ROLES as r (r.valeur)}<Interrupteur checked={aLeRole(r.valeur, l.valeur)} onchange={() => basculer(r.valeur, l.valeur)} classeTexte="v-note">{r.libelle}</Interrupteur>{/each}</div>
      </div>
    {/each}
    <div class="plbls-field">
      <span class="plbls-field__label">Corrections avant de redemander à Claude</span>
      <Segments label="Tours de correction" valeur={atelier.index.tours} onchange={(t) => agir(() => atelier.enregistrerIndex({ ...atelier.index, tours: t }))} options={TOURS_ATELIER.map((t) => ({ valeur: t, label: String(t) }))} />
    </div>
  </section>

  <section>
    <h3>Modèles en ligne</h3>
    <p class="ia-detail">Colle la clé donnée par un fournisseur pour te servir de ses modèles. Elle reste chiffrée sur cet ordinateur, mais les fichiers du dossier partent chez lui. {cloud ? `${cloud} modèle${cloud > 1 ? 's' : ''} en ligne disponible${cloud > 1 ? 's' : ''}.` : ''}</p>
    {#each FOURNISSEURS as f (f.variable)}
      <div class="plbls-field">
        <label class="plbls-field__label" for="at-cle-{f.variable}">{f.nom}</label>
        <input id="at-cle-{f.variable}" class="plbls-input" type="password" autocomplete="off" spellcheck="false" placeholder={f.variable} bind:value={cles[f.variable]} onchange={() => agir(() => atelier.enregistrerCles({ ...cles }))} />
      </div>
    {/each}
    <IaErreur brut={atelier.sondage.erreur} />
    <Bouton variante="discret" compact icone="actualise" occupe={atelier.sondage.en} disabled={!atelier.etat?.pi} onclick={() => atelier.sonder()}>Actualiser la liste des modèles</Bouton>
  </section>

  {#if atelier.index.projets.length}
    <section>
      <h3>Dossiers</h3>
      {#each atelier.index.projets as p (p)}
        <div class="ia-ligne"><span class="v-ell" title={p}>{nomProjet(p)}</span><BoutonIcone icone="x" taille="sm" label="Retirer {nomProjet(p)}" onclick={() => agir(() => atelier.retirerProjet(p))} /></div>
      {/each}
    </section>
  {/if}

  <details class="ia-technique">
    <summary>Détails techniques</summary>
    {#if atelier.etat?.pi}<p class="ia-detail">Pi {atelier.etat.pi_version}, little-coder {atelier.etat.renfort_version}, avec Node.js.</p>{/if}
    <div class="plbls-field">
      <span class="plbls-field__label">Mémoire de la discussion</span>
      <Segments label="Mémoire de la discussion" valeur={atelier.index.contexte} onchange={(c) => agir(() => atelier.enregistrerIndex({ ...atelier.index, contexte: c }))} options={CONTEXTES_ATELIER.map((c) => ({ valeur: c, label: `${c / 1024}k`, titre: `${c.toLocaleString('fr-FR')} jetons` }))} />
      <span class="v-note">En jetons. L’Atelier en a besoin d’au moins 32 768. Le reste se règle par modèle, dans une discussion.</span>
    </div>
  </details>
</IaPanneau>

<style>
  .at-role { display: flex; flex-direction: column; gap: 4px; padding: 6px 0; border-top: 1px solid var(--trait); }
  .at-editeur { max-width: 130px; }
  .at-roles { display: flex; gap: 12px; flex-wrap: wrap; }
</style>
