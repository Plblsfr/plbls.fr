<script lang="ts">
  import { Alerte, Attente, Bouton, BoutonIcone, confirmer, EtatVide, Icon, Interrupteur, pluriel, type IconName } from '@plbls/ui-svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { messageOf, notify } from '$plbls/lib/ui'
  import { phraseArr } from '$plbls/sections/entracte/arr'
  import ArrRaisons from '$plbls/sections/entracte/ArrRaisons.svelte'
  import RegieSpaces from './RegieSpaces.svelte'
  import RegieTool from './RegieTool.svelte'
  import { alertesPropres, bytes, indexeursEnPanne, problems, regieApi, serviceEnDefaut, serviceName, serviceState, sortIndexers, torrentState, type Blocked, type Indexer, type RegieStatus, type Service, type Space, type Suggestion, type Tool, type Tools } from './regie'

  const ICONES: Record<string, IconName> = { prowlarr: 'cherche', radarr: 'film', sonarr: 'tele', lidarr: 'note', qbittorrent: 'telecharge', 'cross-seed': 'copie', bazarr: 'bulle', jellyfin: 'lecture', jellyseerr: 'coeur', readarr: 'notes', sabnzbd: 'telecharge', autobrr: 'onde', tdarr: 'video' }
  const INCONNU: Record<string, string> = {
    radarr: 'ses téléchargements bloqués sont inconnus', sonarr: 'ses téléchargements bloqués sont inconnus', lidarr: 'ses téléchargements bloqués sont inconnus',
    prowlarr: 'l’état des sites de recherche est inconnu', qbittorrent: 'les téléchargements en erreur sont inconnus',
  }

  let outils = $state.raw<Tools | null>(null)
  let status = $state.raw<RegieStatus | null>(null)
  let disques = $state.raw<Space[] | null>(null)
  const placer = () => void regieApi.spaces().then((r) => (disques = r.disks), () => (disques ??= []))
  let enErreur = $state<number | null>(0)
  let erreur = $state('')
  let loading = $state(false)
  let busy = $state('')
  let ouvert = $state('')
  let ajout = $state(false)
  let choisi = $state.raw<Suggestion | null>(null)

  const date = (s: string) => new Date(s).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })
  const indexers = $derived(status ? sortIndexers(status.indexers) : [])
  const panne = $derived(status ? indexeursEnPanne(status) : [])
  const count = $derived(status ? problems(status, enErreur ?? 0) : 0)
  const defauts = $derived(status ? status.services.filter((s) => serviceEnDefaut(s, panne)) : [])
  const allumes = $derived(outils?.tools.filter((t) => t.enabled).length ?? 0)
  const muets = $derived(status ? status.services.filter((s) => (!s.reachable || s.error) && INCONNU[s.kind]) : [])
  const suiviInconnu = $derived(enErreur === null && !!status?.services.some((s) => s.kind === 'qbittorrent'))
  const inaccessibles = $derived(status?.disks.filter((d) => !d.accessible) ?? [])
  const LIBRE: Suggestion = { kind: 'autre', name: '', role: '', address: null }

  async function lireEtat() {
    const [s, d] = await Promise.all([regieApi.status(), regieApi.downloads().catch(() => null)])
    status = s
    enErreur = d?.torrents && !d.error ? d.torrents.filter((t) => torrentState(t.state).group === 'error').length : null
    placer()
  }
  async function load() {
    loading = true
    try {
      outils = await regieApi.tools()
      await lireEtat()
      erreur = ''
    } catch (e) { erreur = messageOf(e, 'Impossible de lire l’état des outils pour le moment.') } finally { loading = false }
  }
  $effect(() => { void load() })

  const etatDe = (t: Tool) => {
    const s = status?.services.find((x) => x.key === t.id)
    if (!t.enabled) return { label: 'Éteint', tone: 'off' }
    return s ? serviceState({ ...s, alerts: alertesPropres(s, panne) }) : { label: 'Lecture…', tone: 'off' }
  }

  async function enregistre(t: Tool): Promise<string> {
    await load()
    if (!t.enabled) return 'Enregistré.'
    const s = status?.services.find((x) => x.key === t.id)
    if (s?.reachable && !s.error) return `Enregistré, ${t.name} répond.`
    return `Enregistré, mais ${t.name} ne répond pas bien : ${s?.error ? phraseArr(s.error, s.kind, s.error) : 'état inconnu.'}`
  }
  async function ajoute(t: Tool): Promise<string> {
    const message = await enregistre(t)
    ajout = false
    choisi = null
    ouvert = t.id
    notify.ok(message)
    return message
  }
  async function basculer(t: Tool, enabled: boolean, champ: HTMLInputElement) {
    busy = t.id
    try {
      await regieApi.setTool(t.id, { enabled })
      notify.ok(enabled ? `${t.name} est rallumé.` : `${t.name} est éteint, ses réglages sont gardés.`)
      await load()
    } catch (e) { champ.checked = !enabled; notify.error(e, `${t.name} n’a pas pu être ${enabled ? 'rallumé' : 'éteint'}`) } finally { busy = '' }
  }
  async function retire(t: Tool) {
    ouvert = ''
    notify.ok(`${t.name} est retiré.`)
    await load()
  }

  async function test(i: Indexer) {
    busy = `i${i.id}`
    try {
      const r = await regieApi.testIndexer(i.id)
      if (r.ok) notify.ok(`« ${i.name} » répond.`)
      else notify.fail(`« ${i.name} » : ${phraseArr(r.message ?? '', 'prowlarr', 'le test a échoué.')}`)
      await load()
    } catch (e) { notify.error(e, 'Le test n’a pas pu être lancé') } finally { busy = '' }
  }

  const titre = (b: Blocked) => (b.media ? [b.media.title, b.media.detail].filter(Boolean).join(' · ') : b.title)

  async function remove(b: Blocked, retry: boolean) {
    const nom = serviceName(b.service)
    const ok = await confirmer({
      titre: retry ? `Chercher une autre version de « ${titre(b)} » ?` : `Supprimer « ${titre(b)} » ?`,
      message: retry ? `Le fichier déjà reçu est effacé, et ${nom} en cherche un autre.` : `Le fichier déjà reçu est effacé du disque. ${nom} ne cherchera pas d’autre version.`,
      action: retry ? 'Chercher une autre version' : 'Supprimer',
      destructif: true,
    })
    if (!ok) return
    busy = `q${b.service}${b.id}`
    try {
      await regieApi.removeFromQueue(b.service, b.id, retry)
      notify.ok(retry ? 'Supprimé, une autre version est cherchée.' : 'Supprimé.')
      await load()
    } catch (e) { notify.error(e, 'Le téléchargement n’a pas pu être supprimé') } finally { busy = '' }
  }

  const noteSite = (i: Indexer) => {
    if (!i.enabled) return 'Désactivé dans Prowlarr'
    if (i.failing) return [i.last_failure ? `En panne, dernier échec le ${date(i.last_failure)}` : 'En panne', i.disabled_until ? `nouvel essai le ${date(i.disabled_until)}` : ''].filter(Boolean).join(', ')
    return ({ private: 'Privé', public: 'Public', semiPrivate: 'Semi-privé' } as Record<string, string>)[i.privacy ?? ''] ?? i.privacy ?? ''
  }

  completerEntete(() => ({ detail: status && outils ? `${pluriel(allumes, 'outil')} ${allumes > 1 ? 'allumés' : 'allumé'}, ${count ? `${count} à traiter` : suiviInconnu ? 'vérification incomplète' : 'tout va bien'}` : undefined, outils: actions }))
</script>

{#snippet actions()}<BoutonIcone icone="actualise" label="Actualiser" disabled={loading} onclick={() => void load()} />{/snippet}

{#snippet bloque(b: Blocked)}
  {@const etat = b.state ? phraseArr(b.state, b.service, '') : ''}
  <li><div class="ad-l">
    <span class="ad-ic {b.level === 'error' ? 'dgr' : 'att'}"><Icon name={ICONES[b.service] ?? 'film'} size={18} /></span>
    <span class="t"><b>{titre(b)}</b><small>{serviceName(b.service)}{etat ? ` · ${etat}` : ''}</small><small><ArrRaisons messages={b.messages} service={b.service} /></small>{#if b.media}<small class="v-mono">{b.title}</small>{/if}</span>
    <span class="ad-rang">
      <Bouton variante="contour" compact disabled={busy === `q${b.service}${b.id}`} onclick={() => void remove(b, true)}>Chercher une autre version</Bouton>
      <Bouton variante="discret" compact danger disabled={busy === `q${b.service}${b.id}`} onclick={() => void remove(b, false)}>Supprimer</Bouton>
    </span>
  </div></li>
{/snippet}

{#snippet defaut(s: Service)}
  {@const alertes = alertesPropres(s, panne)}
  {@const etat = serviceState({ ...s, alerts: alertes })}
  <li><div class="ad-l">
    <span class="ad-ic {etat.tone === 'dgr' ? 'dgr' : 'att'}"><Icon name={ICONES[s.kind] ?? 'boite'} size={18} /></span>
    <span class="t"><b>{s.name}</b>
      {#if !s.configured}<small>Il manque son adresse ou sa clé.</small>{/if}
      {#if s.error}<small role="alert"><ArrRaisons messages={[s.error]} service={s.kind} defaut="La lecture de {s.name} a échoué." /></small>{/if}
      {#each alertes as a (a.source + a.message)}<small><ArrRaisons messages={[a.message]} service={s.kind} defaut="{s.name} signale un problème." /></small>{/each}
    </span>
    <span class="rg-etat {etat.tone}">{etat.label}</span>
  </div></li>
{/snippet}

{#snippet site(i: Indexer)}
  <li><div class="ad-l">
    <span class="ad-pt {i.enabled ? (i.failing ? 'dgr' : '') : 'off'}"></span>
    <span class="t"><b>{i.name}</b><small>{noteSite(i)}</small></span>
    <Bouton variante="contour" compact disabled={busy === `i${i.id}`} onclick={() => void test(i)}>Essayer</Bouton>
  </div></li>
{/snippet}

<div class="ad-page">
  {#if !outils}
    <Attente {erreur} reessayer={load} texte="Lecture des outils…" />
  {:else}
    {#if erreur}<Attente {erreur} reessayer={load} />{/if}
    {#if count && status}
      <section class="ad-col" aria-labelledby="rg-traiter">
        <h2 class="ad-h" id="rg-traiter">À traiter</h2>
        <ul class="ad-carte">
          {#each status.queue as b (b.service + b.id)}{@render bloque(b)}{/each}
          {#if enErreur}
            <li><div class="ad-l"><span class="ad-ic dgr"><Icon name="telecharge" size={18} /></span><span class="t"><b>{pluriel(enErreur, 'téléchargement')} en erreur</b></span><a class="plbls-button plbls-button--compact plbls-button--contour" href="{hrefs.medias('telechargements')}?etat=error">Voir</a></div></li>
          {/if}
          {#each defauts as s (s.key)}{@render defaut(s)}{/each}
          {#each panne as i (i.id)}{@render site(i)}{/each}
          {#each inaccessibles as d (d.service + d.path)}<li><div class="ad-l"><span class="ad-ic dgr"><Icon name="boite" size={18} /></span><span class="t"><b class="v-mono">{d.path}</b><small>{serviceName(d.service)} n’arrive plus à ouvrir ce dossier.</small></span></div></li>{/each}
        </ul>
        {#each muets as s (s.key)}<p class="v-note rg-muet">{s.name} ne répond pas bien : {INCONNU[s.kind]}.</p>{/each}
      </section>
    {/if}

    <section class="ad-col" aria-labelledby="rg-outils">
      <div class="ad-rang"><h2 class="ad-h ad-grow" id="rg-outils">Outils</h2><Bouton variante="contour" compact icone="plus" aria-expanded={ajout} onclick={() => { ajout = !ajout; choisi = null }}>Ajouter un outil</Bouton></div>
      {#if ajout}
        <div class="ad-carte pad ad-col rg-ajout">
          <div class="ad-rang"><b class="ad-grow">{choisi ? choisi.name || 'Un autre outil' : 'Quel outil veux-tu ajouter ?'}</b><BoutonIcone icone="x" label="Fermer" onclick={() => { ajout = false; choisi = null }} /></div>
          {#if choisi}
            {#key choisi}<RegieTool modele={choisi} onenregistre={ajoute} onannuler={() => (choisi = null)} />{/key}
          {:else}
            <div class="rg-choix">
              {#each outils.suggestions as s (s.kind)}<Bouton variante="contour" compact title={s.role} onclick={() => (choisi = s)}>{s.name}</Bouton>{/each}
              <Bouton compact icone="plus" onclick={() => (choisi = LIBRE)}>Un autre outil</Bouton>
            </div>
          {/if}
        </div>
      {/if}
      {#if outils.tools.length}
        <ul class="ad-carte">
          {#each outils.tools as t (t.id)}
            {@const etat = etatDe(t)}
            <li>
              <div class="ad-l rg-outil" class:off={!t.enabled}>
                <button type="button" class="rg-plie" aria-expanded={ouvert === t.id} aria-controls="rg-o-{t.id}" onclick={() => (ouvert = ouvert === t.id ? '' : t.id)}>
                  <span class="ad-ic"><Icon name={ICONES[t.kind] ?? 'boite'} size={18} /></span>
                  <span class="rg-nom"><b>{t.name}</b>{#if t.role}<small>{t.role}</small>{/if}</span>
                  <span class="rg-etat {etat.tone}">{etat.label}</span>
                </button>
                <Interrupteur checked={t.enabled} disabled={busy === t.id} classeTexte="v-sr" onchange={(c, champ) => void basculer(t, c, champ)}>Utiliser {t.name}</Interrupteur>
              </div>
              {#if ouvert === t.id}<div class="rg-ouvert" id="rg-o-{t.id}"><RegieTool outil={t} onenregistre={enregistre} onretire={() => retire(t)} /></div>{/if}
            </li>
          {/each}
        </ul>
      {:else}<EtatVide icone="boite" texte="Aucun outil pour l’instant. Ajoute le premier avec son adresse et sa clé." />{/if}
    </section>

    {#if status}
      <div class="ad-duo">
        <section class="ad-col" aria-labelledby="rg-sites">
          <h2 class="ad-h" id="rg-sites">Sites de recherche</h2>
          {#if indexers.some((i) => !panne.includes(i))}<ul class="ad-carte">{#each indexers.filter((i) => !panne.includes(i)) as i (i.id)}{@render site(i)}{/each}</ul>
          {:else}<p class="v-note rg-muet">{panne.length ? 'Tous les sites sont en panne, voir « À traiter ».' : 'Aucun site annoncé par Prowlarr.'}</p>{/if}
        </section>
        <section class="ad-col" aria-labelledby="rg-place">
          <h2 class="ad-h" id="rg-place">Place sur les disques</h2>
          {#if disques?.length}<RegieSpaces {disques} />
          {:else if !disques}<Attente reessayer={placer} texte="Calcul de la place…" />
          {:else if status.disks.some((d) => d.accessible)}
            <Alerte ton="info">La part de chaque type n’a pas pu être lue.</Alerte>
            <ul class="ad-carte">{#each status.disks.filter((d) => d.accessible) as d (d.service + d.path)}<li><div class="ad-l"><span class="t"><b class="v-mono">{d.path}</b><small>{serviceName(d.service)}</small></span><small>{d.free === null ? '' : `${bytes(d.free)} libres`}</small></div></li>{/each}</ul>
          {:else}<p class="v-note rg-muet">Aucun dossier annoncé par Radarr, Sonarr ou Lidarr.</p>{/if}
        </section>
      </div>
    {/if}
  {/if}
</div>

<style>
  ul { margin: 0; padding: 0; list-style: none; }
  .rg-muet { margin: 0; }
  .rg-ajout { gap: 16px; }
  .rg-choix { display: flex; flex-wrap: wrap; gap: 8px; }
  .rg-outil.off .ad-ic { opacity: .5; }
  .rg-outil.off b { color: var(--gris); }
  .rg-plie { display: flex; align-items: center; gap: 14px; flex: 1 1 200px; min-width: 0; min-height: 44px; padding: 0; border: 0; border-radius: var(--r-s); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .rg-plie:focus-visible { outline: none; box-shadow: var(--anneau); }
  .rg-nom { display: flex; flex: 1; flex-direction: column; min-width: 0; overflow-wrap: anywhere; }
  .rg-nom b { font-weight: 600; }
  .rg-etat { font-size: 14px; font-weight: 600; text-align: right; font-variant-numeric: tabular-nums; }
  .rg-etat.ok { color: var(--ok); }
  .rg-etat.att { color: var(--attention); }
  .rg-etat.dgr { color: var(--danger); }
  .rg-etat.off { color: var(--gris); }
  .rg-ouvert { padding: 4px 18px 18px 68px; }
  @media (max-width: 720px) { .rg-ouvert { padding: 4px 14px 16px; } .rg-outil { flex-wrap: nowrap; } }
</style>
