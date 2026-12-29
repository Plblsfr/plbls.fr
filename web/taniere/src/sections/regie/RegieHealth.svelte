<script lang="ts">
  import { Icon, confirmer, Etiquette, Bouton, BoutonIcone, Attente } from '@plbls/ui-svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { garderPlace } from '$plbls/lib/place.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { notify, messageOf } from '$plbls/lib/ui'
  import { phraseArr } from '$plbls/sections/entracte/arr'
  import ArrRaisons from '$plbls/sections/entracte/ArrRaisons.svelte'
  import { alertesPropres, bytes, indexerState, indexeursEnPanne, problems, regieApi, serviceEnDefaut, serviceName, serviceState, sortIndexers, speed, torrentState, type Blocked, type Disk, type Indexer, type RegieStatus, type Service } from './regie'

  let status = $state<RegieStatus | null>(null)
  let enErreur = $state<number | null>(0)
  let erreur = $state('')
  let loading = $state(false)
  let busy = $state('')

  const date = (s: string | null) => (s ? new Date(s).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' }) : '')
  const indexers = $derived(status ? sortIndexers(status.indexers) : [])
  const panne = $derived(status ? indexeursEnPanne(status) : [])
  const count = $derived(status ? problems(status, enErreur ?? 0) : 0)
  const defauts = $derived(status ? status.services.filter((s) => serviceEnDefaut(s, panne)) : [])
  const bons = $derived(status ? status.services.filter((s) => !serviceEnDefaut(s, panne)) : [])
  const marchent = $derived(bons.filter((s) => s.configured).length)
  const muets = $derived(status ? status.services.filter((s) => s.configured && (!s.reachable || s.error)) : [])
  const suiviInconnu = $derived(enErreur === null && !!status?.services.some((s) => s.key === 'qbittorrent' && s.configured))

  const INCONNU: Record<string, string> = {
    radarr: 'ses téléchargements bloqués sont inconnus', sonarr: 'ses téléchargements bloqués sont inconnus', lidarr: 'ses téléchargements bloqués sont inconnus',
    prowlarr: 'l’état des indexeurs est inconnu', qbittorrent: 'les téléchargements en erreur sont inconnus',
  }

  async function load() {
    loading = true
    try {
      const [s, d] = await Promise.all([regieApi.status(), regieApi.downloads().catch(() => null)])
      status = s
      enErreur = d?.torrents && !d.error ? d.torrents.filter((t) => torrentState(t.state).group === 'error').length : null
      erreur = ''
    } catch (e) { erreur = messageOf(e, 'Impossible de lire l’état des services pour le moment.') } finally { loading = false }
  }
  $effect(() => { void load() })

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

  completerEntete(() => ({ detail: status ? (count ? `${count} à traiter` : suiviInconnu ? 'Vérification incomplète' : 'Tout va bien') : undefined, outils }))
</script>

{#snippet outils()}<BoutonIcone icone="actualise" label="Actualiser" disabled={loading} onclick={() => void load()} />{/snippet}

{#snippet service(s: Service)}
  {@const alertes = alertesPropres(s, panne)}
  {@const etat = serviceState({ ...s, alerts: alertes })}
  <li class="rg-item">
    <span class="grow rg-body">
      <strong>{s.name}{#if s.version}<span class="v-mono v-mute rg-version">{s.version}</span>{/if}</strong>
      {#if s.transfer}<span class="v-note">Réception {speed(s.transfer.download_speed)} · envoi {speed(s.transfer.upload_speed)}{s.transfer.connection === 'connected' ? '' : ` · ${s.transfer.connection === 'firewalled' ? 'derrière un pare-feu' : 'déconnecté'}`}</span>{/if}
      {#if s.error}<span class="rg-err" role="alert"><ArrRaisons messages={[s.error]} service={s.key} defaut="La lecture de {s.name} a échoué." /></span>{/if}
      {#each alertes as a (a.source + a.message)}
        <span class:rg-err={a.level === 'error'} class:rg-warn={a.level === 'warning'}><ArrRaisons messages={[a.message]} service={s.key} defaut="{s.name} signale un problème." /></span>
      {/each}
    </span>
    <span class="v-tag {etat.tone}">{etat.label}</span>
  </li>
{/snippet}

{#snippet bloque(b: Blocked)}
  {@const etat = b.state ? phraseArr(b.state, b.service, '') : ''}
  <li class="rg-item">
    <span class="grow rg-body">
      <strong class="rg-titre">{titre(b)}</strong>
      {#if b.media}<span class="v-mono v-mute rg-fichier">{b.title}</span>{/if}
      <span class="v-note">{serviceName(b.service)}{etat ? ` · ${etat}` : ''}</span>
      <span class:rg-err={b.level === 'error'} class:rg-warn={b.level === 'warning'}><ArrRaisons messages={b.messages} service={b.service} /></span>
    </span>
    <span class="v-tag {b.level === 'error' ? 'dgr' : 'att'}">{b.level === 'error' ? 'En erreur' : 'Avertissement'}</span>
    <Bouton variante="contour" compact disabled={busy === `q${b.service}${b.id}`} onclick={() => void remove(b, true)}>Chercher une autre version</Bouton>
    <Bouton variante="contour" compact danger disabled={busy === `q${b.service}${b.id}`} onclick={() => void remove(b, false)}>Supprimer</Bouton>
  </li>
{/snippet}

{#snippet indexeur(i: Indexer)}
  {@const etat = indexerState(i)}
  <li class="rg-item">
    <span class="grow rg-body">
      <strong>{i.name}</strong>
      <span class="v-note">{[i.protocol, i.privacy === 'private' ? 'privé' : i.privacy === 'public' ? 'public' : i.privacy === 'semiPrivate' ? 'semi-privé' : i.privacy].filter(Boolean).join(' · ')}</span>
      {#if i.enabled && i.failing}<span class="v-note rg-err">{i.last_failure ? `Dernier échec : ${date(i.last_failure)}` : 'En échec'}{i.disabled_until ? ` · suspendu jusqu’au ${date(i.disabled_until)}` : ''}</span>{/if}
    </span>
    <span class="v-tag {etat.tone}">{etat.label}</span>
    <Bouton variante="contour" compact disabled={busy === `i${i.id}`} onclick={() => void test(i)}>Tester</Bouton>
  </li>
{/snippet}

{#snippet disque(d: Disk)}
  <li class="rg-item">
    <span class="grow rg-body"><strong class="v-mono rg-titre">{d.path}</strong><span class="v-note">{serviceName(d.service)}</span></span>
    {#if d.accessible}<span class="v-note">{d.free === null ? '' : `${bytes(d.free)} libres`}</span>{:else}<Etiquette ton="danger">Inaccessible</Etiquette>{/if}
  </li>
{/snippet}

{#snippet liste(services: Service[], trouves: Indexer[], disques: Disk[])}
  <section class="film-section">
    <h2 class="v-titre">Services</h2>
    <ul class="rg-list">{#each services as s (s.key)}{@render service(s)}{/each}</ul>
  </section>
  {#if !count}
    <section class="film-section">
      <h2 class="v-titre">Téléchargements bloqués</h2>
      <p class="v-note">Aucun téléchargement bloqué dans Radarr, Sonarr ou Lidarr.</p>
    </section>
  {/if}
  <section class="film-section">
    <h2 class="v-titre">Indexeurs</h2>
    {#if !indexers.length}
      <p class="v-note">Aucun indexeur annoncé par Prowlarr.</p>
    {:else}
      <ul class="rg-list">{#each trouves as i (i.id)}{@render indexeur(i)}{/each}</ul>
    {/if}
  </section>
  <section class="film-section">
    <h2 class="v-titre">Disques</h2>
    {#if !status?.disks.length}
      <p class="v-note">Aucun dossier racine annoncé.</p>
    {:else}
      <ul class="rg-list">{#each disques as d (d.service + d.path)}{@render disque(d)}{/each}</ul>
    {/if}
  </section>
{/snippet}

<div class="film-page" use:garderPlace>
  {#if !status}
    <Attente {erreur} reessayer={load} texte="Lecture de l’état des services…" />
  {:else}
    {#if erreur}<Attente {erreur} reessayer={load} />{/if}
    {#if !count}
      {@render liste(status.services, indexers, status.disks)}
    {:else}
      <section class="film-section">
        <h2 class="v-titre">À traiter</h2>
        <ul class="rg-list">
          {#each status.queue as b (b.service + b.id)}{@render bloque(b)}{/each}
          {#if enErreur}
            <li class="rg-item">
              <span class="grow rg-body"><strong>{enErreur} téléchargement{enErreur > 1 ? 's' : ''} en erreur</strong></span>
              <a class="plbls-button plbls-button--compact plbls-button--contour" href="{hrefs.medias('telechargements')}?etat=error">Voir</a>
            </li>
          {/if}
          {#each defauts as s (s.key)}{@render service(s)}{/each}
          {#each panne as i (i.id)}{@render indexeur(i)}{/each}
          {#each status.disks.filter((d) => !d.accessible) as d (d.service + d.path)}{@render disque(d)}{/each}
        </ul>
        {#each muets as s (s.key)}<p class="v-note rg-inconnu">{s.name} ne répond pas : {INCONNU[s.key]}.</p>{/each}
      </section>
      <details class="rg-reste">
        <summary>{marchent ? `${marchent} service${marchent > 1 ? 's fonctionnent' : ' fonctionne'}` : 'Voir le reste'} <Icon name="bas" size={16} /></summary>
        {@render liste(bons, indexers.filter((i) => !panne.includes(i)), status.disks.filter((d) => d.accessible))}
      </details>
    {/if}
  {/if}
</div>

<style>
  .rg-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--espace-2); }
  .rg-item { display: flex; align-items: center; flex-wrap: wrap; gap: var(--espace-2); padding: var(--espace-2) var(--espace-3); border-radius: var(--r); background: var(--surface); box-shadow: var(--o1); }
  .rg-item > a { text-decoration: none; }
  .rg-body { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1 1 220px; }
  .rg-titre { overflow-wrap: anywhere; }
  .rg-fichier { font-size: 12px; overflow-wrap: anywhere; }
  .rg-version { margin-left: var(--espace-2); font-weight: 400; }
  .rg-err { color: var(--danger); }
  .rg-warn { color: var(--attention); }
  .rg-inconnu { margin: 0; }
  .rg-reste { display: flex; flex-direction: column; }
  .rg-reste > summary { display: inline-flex; align-items: center; gap: var(--espace-2); min-height: max(32px, var(--cible)); font-weight: 600; font-size: 14px; list-style: none; cursor: pointer; }
  .rg-reste > summary::-webkit-details-marker { display: none; }
  .rg-reste > summary:focus-visible { outline: none; border-radius: var(--r-xs); box-shadow: var(--anneau); }
  .rg-reste[open] > summary > :global(.icon) { transform: rotate(180deg); }
  .rg-reste > section { margin-top: var(--espace-4); }
</style>
