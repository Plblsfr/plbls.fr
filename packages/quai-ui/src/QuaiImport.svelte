<script lang="ts">
  import Icon from './Icon.svelte'
  import { confirmer, hrefs, notify } from './hote'
  import {
    bilanImport, choixServiceImport, choixVariableImport, decisionVariable, decisionsImport, demandeImport, etatRessourceImport, groupesVariables, nomPortee, porteesImport, quaiApi,
    raisonVariableImport, remarquesParService, reprendreCompose, resumeBrouillon, statutRouteImport, statutServiceImport, statutVariableImport, texteChamp, valeurVariableImport,
    type ApercuImport, type ChoixService, type DemandeImport, type ResultatImport,
  } from './quai'

  const transmis = reprendreCompose()
  let compose = $state(transmis?.compose ?? '')
  let projet = $state(transmis ? transmis.projet : 'plbls')
  let prefixe = $state('')
  let env = $state(transmis?.env ?? '')
  let conteneurs = $state(true)
  let apercu = $state.raw<ApercuImport | null>(null)
  let demande = $state.raw<DemandeImport | null>(null)
  let choixServices = $state<Record<string, ChoixService>>({})
  let choixVariables = $state<Record<string, string>>({})
  let existants = $state.raw<string[]>([])
  let resultat = $state.raw<ResultatImport | null>(null)
  let busy = $state(false)

  const saisie = $derived(demandeImport({ compose, projet, prefixe, env, conteneurs }))
  const perime = $derived(!!demande && JSON.stringify(demande) !== JSON.stringify(saisie))
  const portees = $derived(apercu ? porteesImport(apercu, existants, choixServices) : [])
  const bilan = $derived(bilanImport(apercu, choixServices, choixVariables, existants))
  const groupes = $derived(apercu ? groupesVariables(apercu.variables) : [])
  const remarques = $derived(apercu ? remarquesParService([...apercu.warnings, ...apercu.notes]) : [])
  const brouillon = $derived(resumeBrouillon(resultat?.draft ?? null))
  const rien = $derived(!bilan.creer && !bilan.remplacer && !bilan.routes && !bilan.variables)

  async function lireFichier(e: Event, cible: 'compose' | 'env') {
    const f = (e.currentTarget as HTMLInputElement).files?.[0]
    if (!f) return
    try {
      const t = await f.text()
      if (cible === 'compose') compose = t
      else env = t
    } catch (err) { notify.error(err, 'Le fichier n’a pas pu être lu') }
  }

  async function voir() {
    if (!compose.trim()) return
    busy = true
    const d = saisie
    try {
      const [a, s] = await Promise.all([quaiApi.apercuCompose(d), quaiApi.services().catch(() => null)])
      apercu = a
      demande = d
      existants = s?.services.map((x) => x.name) ?? []
      choixServices = {}
      choixVariables = {}
      resultat = null
    } catch (e) { notify.error(e, 'L’aperçu de l’import est indisponible') } finally { busy = false }
  }

  async function appliquer() {
    if (!apercu || !demande || perime) return
    const morceaux = [bilan.creer ? `${bilan.creer} ${bilan.creer > 1 ? 'services créés' : 'service créé'} (arrêtés)` : '', bilan.remplacer ? `${bilan.remplacer} ${bilan.remplacer > 1 ? 'définitions remplacées' : 'définition remplacée'}` : '', bilan.routes ? `${bilan.routes} ${bilan.routes > 1 ? 'routes ajoutées' : 'route ajoutée'}` : '', bilan.variables ? `${bilan.variables} ${bilan.variables > 1 ? 'variables ajoutées' : 'variable ajoutée'} au brouillon du coffre` : ''].filter(Boolean)
    const ok = await confirmer({ titre: `Importer le projet ${apercu.project} ?`, message: `${morceaux.join(', ')}. Les réseaux et volumes existants sont adoptés. Rien ne démarre dans Docker et rien n’est écrit dans le coffre avant l’application du brouillon.`, action: 'Importer' })
    if (!ok) return
    busy = true
    try {
      resultat = await quaiApi.importerCompose({ ...demande, decisions: decisionsImport(apercu, choixServices, choixVariables) })
      apercu = null
      demande = null
      notify.ok('Import appliqué.')
    } catch (e) { notify.error(e, 'L’import n’a pas abouti') } finally { busy = false }
  }

  function recommencer() {
    resultat = null
    compose = ''
    env = ''
  }
</script>

<div class="film-page qa-page qa-import">
  <a class="qa-retour" href={hrefs.quai()}>← Vue d’ensemble</a>
  <header class="qa-tete">
    <div class="qa-tete-texte">
      <h2 class="v-titre qa-grand">Import depuis Dokploy</h2>
      <p class="qa-sous">Reprend une stack Compose : services, routes Traefik, réseaux et volumes, variables. Les services sont créés arrêtés, Dokploy continue de tourner ; chacun se reprend ensuite depuis sa fiche.</p>
    </div>
  </header>

  {#if resultat}
    <section class="qa-carte qa-pile" aria-labelledby="qa-titre-resultat">
      <h3 id="qa-titre-resultat" class="v-titre qa-moyen">Projet {resultat.project} importé</h3>
      <dl class="qa-def">
        <dt>Services créés</dt><dd class="v-mono">{resultat.services.created.join(', ') || 'aucun'}</dd>
        <dt>Définitions remplacées</dt><dd class="v-mono">{resultat.services.updated.join(', ') || 'aucune'}</dd>
        {#if resultat.services.skipped.length}<dt>Ignorés</dt><dd class="v-mono">{resultat.services.skipped.join(', ')}</dd>{/if}
        <dt>Routes ajoutées</dt><dd class="v-mono">{resultat.routes.created.map((r) => `${r.domain}${r.path_prefix} → ${r.service}:${r.port}`).join(', ') || 'aucune'}</dd>
        {#if resultat.routes.conflicts.length}<dt>Routes en conflit</dt><dd class="v-mono">{resultat.routes.conflicts.map((r) => `${r.domain}${r.path_prefix} (${r.service})`).join(', ')} : laissées telles quelles</dd>{/if}
        <dt>Adoptés</dt><dd class="v-mono">{[...resultat.adopted.networks, ...resultat.adopted.volumes].join(', ') || 'aucun'}</dd>
        <dt>Variables</dt><dd>{resultat.variables.keys.length} {resultat.variables.keys.length > 1 ? 'clés' : 'clé'} ({resultat.variables.operations} {resultat.variables.operations > 1 ? 'opérations' : 'opération'}){resultat.variables.skipped.length ? ` · ignorées : ${resultat.variables.skipped.map((s) => `${s.key} (${s.reason})`).join(', ')}` : ''}</dd>
        {#if resultat.proxy_reloaded === false}<dt>Proxy</dt><dd>quai-proxy injoignable : il lira les routes à son prochain rechargement</dd>{/if}
      </dl>
      <div class="plbls-alert" role="status"><p class="plbls-alert__corps">Rien n’est encore écrit dans le coffre : {brouillon.texte ? `le brouillon compte ${brouillon.texte}` : 'le brouillon est vide'}. Revoir et appliquer le brouillon avant de reprendre les services.</p></div>
      <div class="qa-actions">
        <a class="plbls-button" href={hrefs.quai('coffre')}>Ouvrir le brouillon du coffre</a>
        <a class="plbls-button plbls-button--contour" href={hrefs.quai()}>Vue d’ensemble</a>
        <button class="plbls-button plbls-button--discret" onclick={recommencer}>Importer un autre compose</button>
      </div>
    </section>
  {:else}
    <form class="qa-carte qa-formulaire" onsubmit={(e) => { e.preventDefault(); void voir() }}>
      <div class="qa-champ-large">
        <div class="qa-libelle"><label for="qa-compose" class="plbls-field__label">Compose</label><label class="qa-fichier">Lire un fichier <input type="file" accept=".yml,.yaml,text/yaml" onchange={(e) => void lireFichier(e, 'compose')} /></label></div>
        <textarea id="qa-compose" class="qa-colle" rows="12" bind:value={compose} spellcheck="false" placeholder="services:&#10;  redis:&#10;    image: redis:7-alpine" required></textarea>
      </div>
      <div class="qa-grille">
        <label class="plbls-field qa-champ"><span class="plbls-field__label">Projet Compose</span>
          <input class="plbls-input v-mono" bind:value={projet} placeholder="plbls" autocomplete="off" spellcheck="false" />
          <span class="qa-petit">com.docker.compose.project des conteneurs Dokploy</span>
        </label>
        <label class="plbls-field qa-champ"><span class="plbls-field__label">Préfixe des services (facultatif)</span>
          <input class="plbls-input v-mono" bind:value={prefixe} placeholder="infra-" autocomplete="off" spellcheck="false" />
          <span class="qa-petit">pour un compose de plbls.fr-infra</span>
        </label>
      </div>
      <div class="qa-champ-large">
        <div class="qa-libelle"><label for="qa-env" class="plbls-field__label">.env de la stack (facultatif)</label><label class="qa-fichier">Lire un fichier <input type="file" onchange={(e) => void lireFichier(e, 'env')} /></label></div>
        <textarea id="qa-env" class="qa-colle" rows="6" bind:value={env} spellcheck="false" placeholder="CLE=valeur"></textarea>
        <span class="qa-petit">Celui que Dokploy écrit (onglet Environment, références Vault résolues). Les valeurs secrètes ne sont jamais réaffichées.</span>
      </div>
      <label class="plbls-checkbox">
        <input class="plbls-checkbox__input" type="checkbox" bind:checked={conteneurs} />
        <span class="plbls-checkbox__case"></span>
        <span class="plbls-checkbox__texte">Lire l’environnement des conteneurs du projet (valeurs absentes du .env, labels Traefik des domaines)</span>
      </label>
      <div class="qa-actions">
        <button type="submit" class="plbls-button" disabled={busy || !compose.trim()}>{apercu && perime ? 'Actualiser l’aperçu' : 'Aperçu'}</button>
        {#if perime}<span class="v-note">La saisie a changé depuis l’aperçu.</span>{/if}
      </div>
    </form>

    {#if apercu}
      <section class="qa-bloc" aria-labelledby="qa-titre-services-import">
        <div class="qa-bloc-tete">
          <h3 id="qa-titre-services-import" class="v-titre qa-moyen">Services</h3>
          <span class="v-note">Projet {apercu.project}{apercu.prefix ? ` · préfixe ${apercu.prefix}` : ''}{apercu.docker_available ? '' : ' · Docker injoignable : conteneurs, réseaux et volumes non lus'}</span>
        </div>
        <div class="qa-table-cadre">
          <table class="qa-table qa-table-import">
            <thead><tr><th scope="col">Service</th><th scope="col">Statut</th><th scope="col">Détail</th><th scope="col">Variables</th><th scope="col">Décision</th></tr></thead>
            <tbody>
              {#each apercu.services as s (s.name)}
                {@const st = statutServiceImport(s)}
                {@const choix = choixServiceImport(s)}
                <tr>
                  <td><strong class="v-mono">{s.name}</strong>{#if s.compose_service !== s.name}<div class="qa-petit v-mono">{s.compose_service}</div>{/if}{#if s.container}<div class="qa-petit">Dokploy : {s.container.name} · {s.container.state}</div>{/if}</td>
                  <td><span class="v-tag {st.tone}">{st.label}</span></td>
                  <td class="qa-detail">
                    {#each s.errors as e, i (i)}<div class="qa-rouge">{e}</div>{/each}
                    {#each s.differences as d (d.field)}<div><span class="v-mono">{d.field}</span> : <span class="v-mono qa-avant">{texteChamp(d.current)}</span> → <span class="v-mono">{texteChamp(d.proposed)}</span></div>{/each}
                    {#if s.status === 'new' && s.definition}<div class="v-mono qa-petit">{s.definition.image}:{s.definition.tag}{s.definition.strategy ? ` · ${s.definition.strategy}` : ''}</div>{/if}
                  </td>
                  <td class="qa-petit" title={s.variables.receives.join(', ')}>{s.variables.receives.length} reçues{s.variables.inherited.length ? `, dont ${s.variables.inherited.length} héritées` : ''}</td>
                  <td>
                    {#if choix.length > 1}
                      <select class="plbls-select qa-choix" aria-label="Décision pour {s.name}" value={choixServices[s.name] ?? s.default_decision} onchange={(ev) => (choixServices[s.name] = (ev.currentTarget as HTMLSelectElement).value as ChoixService)}>
                        {#each choix as c (c.value)}<option value={c.value}>{c.label}</option>{/each}
                      </select>
                    {:else}
                      <span class="v-note">{choix[0].label}</span>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>

      {#if apercu.routes.length}
        <section class="qa-bloc" aria-labelledby="qa-titre-routes-import">
          <h3 id="qa-titre-routes-import" class="v-titre qa-moyen">Routes</h3>
          <div class="qa-table-cadre">
            <table class="qa-table">
              <thead><tr><th scope="col">Domaine</th><th scope="col">Service</th><th scope="col">Statut</th><th scope="col">Source</th></tr></thead>
              <tbody>
                {#each apercu.routes as r (r.domain + r.path_prefix)}
                  {@const st = statutRouteImport(r)}
                  <tr>
                    <td class="v-mono">{r.domain}{r.path_prefix}</td>
                    <td class="v-mono">{r.service}:{r.port}</td>
                    <td><span class="v-tag {st.tone}">{st.label}</span>{#if r.existing}<div class="qa-petit">route existante vers {r.existing.service}:{r.existing.port}, gardée</div>{/if}</td>
                    <td class="qa-petit">{r.source === 'container' ? 'labels du conteneur' : 'compose'} · {r.router}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </section>
      {/if}

      {#if apercu.networks.length || apercu.volumes.length}
        <section class="qa-bloc" aria-labelledby="qa-titre-ressources-import">
          <h3 id="qa-titre-ressources-import" class="v-titre qa-moyen">Réseaux et volumes</h3>
          <div class="qa-table-cadre">
            <table class="qa-table">
              <thead><tr><th scope="col">Nom Docker</th><th scope="col">Genre</th><th scope="col">État</th><th scope="col">Services</th></tr></thead>
              <tbody>
                {#each [...apercu.networks.map((r) => ({ r, genre: 'réseau' })), ...apercu.volumes.map((r) => ({ r, genre: 'volume' }))] as x (x.genre + x.r.docker_name)}
                  {@const e = etatRessourceImport(x.r)}
                  <tr>
                    <td class="v-mono">{x.r.docker_name}{#if x.r.docker_name !== x.r.name}<div class="qa-petit">{x.r.name}</div>{/if}</td>
                    <td>{x.genre}{x.r.external ? ', externe' : ''}{x.r.internal ? ', interne' : ''}</td>
                    <td><span class="v-tag {e.tone}">{e.label}</span></td>
                    <td class="v-mono qa-petit">{x.r.services.join(', ')}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
          <p class="v-note">Un réseau ou un volume existant est rejoint ou monté par son nom, jamais recréé ; à l’application, Quai l’adopte et en refuse la suppression.</p>
        </section>
      {/if}

      {#if apercu.variables.length}
        <section class="qa-bloc" aria-labelledby="qa-titre-variables-import">
          <div class="qa-bloc-tete">
            <h3 id="qa-titre-variables-import" class="v-titre qa-moyen">Variables</h3>
            <span class="v-note">Groupées par portée proposée : chaque variable va au seul service qui la lit, ou à Communs avec un héritage par lecteur.</span>
          </div>
          {#each apercu.env.errors as e (e.line)}<p class="v-note qa-rouge">.env, ligne {e.line} : {e.message}</p>{/each}
          {#each apercu.env.warnings as w (w.line)}<p class="v-note">.env, ligne {w.line} : {w.message}</p>{/each}
          {#each groupes as g (g.id)}
            <div class="qa-carte qa-groupe">
              <h4 class="qa-apercu-titre">{g.titre} <span class="v-mono qa-petit">{g.variables.length}</span></h4>
              {#each g.variables as v (v.key)}
                {@const st = statutVariableImport(v)}
                {@const choix = choixVariableImport(v, portees)}
                {@const raison = raisonVariableImport(v)}
                <div class="qa-apercu-ligne">
                  <span class="v-tag {st.tone}">{st.label}</span>
                  <div class="qa-apercu-corps grow">
                    <div><span class="v-mono">{v.key}</span>{#if v.secret} <span class="v-tag">secret</span>{/if}</div>
                    {#if valeurVariableImport(v)}<div class="qa-petit v-mono">{valeurVariableImport(v)}</div>{/if}
                    {#if raison}<div class="qa-petit">{raison}</div>{/if}
                    {#if v.readers.length}<div class="qa-petit">Lue par {v.readers.join(', ')}</div>{/if}
                    {#each v.notes ?? [] as n, i (i)}<div class="qa-petit">{n}</div>{/each}
                  </div>
                  <select class="plbls-select qa-choix" aria-label="Portée de {v.key}" value={decisionVariable(v, choixVariables, portees)} disabled={choix.length < 2} onchange={(ev) => (choixVariables[v.key] = (ev.currentTarget as HTMLSelectElement).value)}>
                    {#each choix as c (c.value)}<option value={c.value}>{c.label}</option>{/each}
                  </select>
                </div>
              {/each}
            </div>
          {/each}
        </section>
      {/if}

      {#if remarques.length}
        <section class="qa-bloc" aria-labelledby="qa-titre-remarques-import">
          <h3 id="qa-titre-remarques-import" class="v-titre qa-moyen">Avertissements</h3>
          <div class="qa-carte qa-pile">
            {#each remarques as [service, liste] (service)}
              <div>
                <h4 class="qa-apercu-titre">{service || 'Stack'}</h4>
                <ul class="qa-remarques">
                  {#each liste as r, i (i)}<li>{#if r.field}<span class="v-mono">{r.field}</span> : {/if}{r.message}</li>{/each}
                </ul>
              </div>
            {/each}
          </div>
        </section>
      {/if}

      <div class="qa-brouillon" role="region" aria-label="Application de l’import">
        <div>
          {#if bilan.bloque}<strong>{bilan.bloque}</strong>
          {:else if rien}<strong>Rien à importer</strong> avec ces décisions.
          {:else}<strong>{[bilan.creer ? `${bilan.creer} à créer` : '', bilan.remplacer ? `${bilan.remplacer} à remplacer` : '', bilan.routes ? `${bilan.routes} ${bilan.routes > 1 ? 'routes' : 'route'}` : '', bilan.variables ? `${bilan.variables} ${bilan.variables > 1 ? 'variables' : 'variable'}` : ''].filter(Boolean).join(' · ')}</strong> · variables ajoutées au brouillon du coffre, pas écrites{/if}
        </div>
        <div class="qa-brouillon-actions">
          <button class="plbls-button v-rose" disabled={busy || perime || !!bilan.bloque || rien} onclick={() => void appliquer()}>Appliquer l’import</button>
        </div>
      </div>
    {/if}
  {/if}
</div>

<style>
  .qa-import { padding-bottom: 0; }
  .qa-retour { font-size: 14px; color: var(--rose-texte); text-decoration: none; }
  .qa-retour:hover { text-decoration: underline; }
  .qa-tete { display: flex; flex-wrap: wrap; gap: var(--espace-4); align-items: flex-end; justify-content: space-between; }
  .qa-tete-texte { display: flex; flex-direction: column; gap: 6px; max-width: 720px; }
  .qa-grand { font-size: clamp(28px, 5vw, 40px); }
  .qa-sous { margin: 0; color: var(--encre-2); font-size: 15px; line-height: 1.5; }
  .qa-formulaire { display: flex; flex-direction: column; gap: var(--espace-4); }
  .qa-champ-large { display: flex; flex-direction: column; gap: 6px; }
  .qa-libelle { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: baseline; justify-content: space-between; }
  .qa-fichier { position: relative; font-size: 13px; color: var(--rose-texte); cursor: pointer; }
  .qa-fichier:hover { text-decoration: underline; }
  .qa-fichier input { position: absolute; inset: 0; opacity: 0; cursor: pointer; width: 100%; }
  .qa-fichier:focus-within { outline: none; box-shadow: var(--anneau); border-radius: var(--r-xs); }
  .qa-grille { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: var(--espace-4); }
  .qa-champ { max-width: none; }
  .qa-champ input { width: 100%; box-sizing: border-box; }
  .qa-colle { width: 100%; box-sizing: border-box; padding: 14px; border: 1px solid var(--trait-fort); border-radius: var(--r); background: var(--dock-fond); color: var(--dock-texte); font-family: var(--f-mono); font-size: 13px; line-height: 1.7; resize: vertical; }
  .qa-colle:focus-visible { outline: none; box-shadow: var(--halo); }
  .qa-actions { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .qa-pile { display: flex; flex-direction: column; gap: var(--espace-3); }
  .qa-bloc { display: flex; flex-direction: column; gap: 14px; }
  .qa-bloc-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: baseline; justify-content: space-between; }
  .qa-table-import { min-width: 760px; }
  .qa-table-import td { vertical-align: top; }
  .qa-detail { font-size: 13px; overflow-wrap: anywhere; max-width: 420px; }
  .qa-avant { color: var(--gris); }
  .qa-choix { min-height: 36px; max-width: 220px; }
  .qa-groupe { display: flex; flex-direction: column; padding: 14px 22px; }
  .qa-apercu-titre { margin: 0 0 4px; font-size: 15px; font-family: var(--f-texte); letter-spacing: 0; }
  .qa-apercu-ligne { display: flex; flex-wrap: wrap; gap: 10px; align-items: baseline; padding: 10px 0; border-top: 1px solid var(--trait); }
  .qa-apercu-ligne .v-tag { flex: none; }
  .qa-apercu-corps { min-width: 0; flex: 1 1 260px; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .qa-remarques { margin: 0; padding-left: 18px; display: flex; flex-direction: column; gap: 4px; font-size: 14px; color: var(--encre-2); overflow-wrap: anywhere; }
  .qa-def { display: grid; grid-template-columns: minmax(140px, max-content) 1fr; gap: 8px 20px; margin: 0; font-size: 14px; }
  .qa-def dt { color: var(--gris); }
  .qa-def dd { margin: 0; overflow-wrap: anywhere; }
  .qa-brouillon { position: sticky; bottom: 0; padding: 14px clamp(16px, 4vw, 40px); border-radius: var(--r-l); box-shadow: var(--o2); background: var(--dock-fond); color: var(--dock-texte); display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; justify-content: space-between; font-size: 14px; z-index: 2; }
  .qa-brouillon-actions { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
</style>
