<script lang="ts">
  import { Icon, EtatVide, Bouton } from '@plbls/ui-svelte'
  import { garderPlace } from '../../../socle/lib/place.svelte'
  import Avatar from '../../../apps/estompe/components/Avatar.svelte'
  import DemandeNotifs from '../components/DemandeNotifs.svelte'
  import Entete from '../../../socle/components/Entete.svelte'
  import { lastViewConv, lastViewHref } from '../../../socle/lib/lastview'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { voice } from '../../../apps/estompe/blocks/vocal/voice.svelte'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import { enumerer, STATUS_LABEL, timeOf } from '../../../socle/lib/format'
  import { apercuMessage } from '../../../apps/estompe/lib/markdown'
  import { reprendre } from '../lib/reprendre.svelte'
  import { servicesNav } from '../lib/servicesnav'
  import { notify } from '../../../socle/lib/ui'
  import { convKeyOf, type ConvKey, type DM, type Mention } from '../../../apps/estompe/lib/types'

  const VISIBLES = 6

  let { oncreate, onecrire }: { oncreate: () => void; onecrire: () => void } = $props()

  const discussions = $derived(app.phase !== 'sections')
  const services = $derived(discussions ? [] : servicesNav({ name: 'home' }).filter((s) => s.id !== 'estompe'))
  reprendre.suivre()

  const reprise = $derived.by(() => {
    const href = lastViewHref(app.meId, app.servers, app.dms)
    const conv = lastViewConv(app.meId, app.servers, app.dms)
    const l = conv && lieu(conv as ConvKey)
    return href && l ? { href, nom: l.dm ? `la conversation avec ${l.nom}` : `#${app.channel(conv.slice(2))?.channel.name}` } : null
  })

  let now = $state(Date.now())
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 30_000)
    return () => clearInterval(t)
  })

  const jour = new Intl.DateTimeFormat('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })
  const courte = new Intl.DateTimeFormat('fr-FR', { day: '2-digit', month: '2-digit' })
  const date = $derived(jour.format(now))
  const salut = $derived.by(() => {
    const h = new Date(now).getHours()
    return h >= 18 || h < 5 ? 'Bonsoir' : 'Bonjour'
  })

  const quand = (iso: string) => new Date(iso).toDateString() === new Date(now).toDateString() ? timeOf(iso) : courte.format(new Date(iso))

  function lieu(key: ConvKey): { nom: string; href: string; dm?: DM } | null {
    if (key.startsWith('d:')) {
      const dm = app.dms.find((x) => x.id === key.slice(2))
      return dm ? { nom: app.nomDe(dm.other.id, dm.other.pseudo), href: hrefs.dm(dm.id), dm } : null
    }
    const c = app.channel(key.slice(2))
    return c ? { nom: `${c.server.name} › # ${c.channel.name}`, href: hrefs.channel(c.server.id, c.channel.id) } : null
  }

  const mentions = $derived.by(() => {
    const ignored = app.notifySettings.ignore_group ?? []
    return app.mentions
      .filter((m) => !(m.group && m.server_id && ignored.includes(m.server_id)))
      .map((m) => ({ m, l: lieu(convKeyOf(m)) }))
      .filter((x): x is { m: Mention; l: NonNullable<ReturnType<typeof lieu>> } => x.l !== null)
  })

  const nonLus = $derived.by(() => {
    const avecMention = new Set(mentions.map((x) => convKeyOf(x.m)))
    return (Object.entries(app.unread) as [ConvKey, number][])
      .filter(([k, n]) => n > 0 && !avecMention.has(k) && k !== app.current)
      .map(([k, n]) => ({ k, n, l: lieu(k) }))
      .filter((x): x is { k: ConvKey; n: number; l: NonNullable<ReturnType<typeof lieu>> } => x.l !== null)
  })

  interface Ligne { cle: string; href: string; qui?: { id: string; pseudo: string; serveur?: string }; nom: string; ou?: string; date?: string; texte: string; n?: number; mention?: boolean }
  const debut = (contenu: string) => apercuMessage(contenu) || 'Pièce jointe'
  const nouveaux = (n: number) => `${n} nouveau${n > 1 ? 'x' : ''} message${n > 1 ? 's' : ''}`

  const aRattraper = $derived.by((): Ligne[] => {
    const pourMoi: Ligne[] = [
      ...mentions.map(({ m, l }) => ({ cle: m.message_id, href: `${l.href}/${m.message_id}`, qui: { ...m.author, serveur: m.server_id }, nom: app.nomDe(m.author.id, m.author.pseudo, m.server_id), ou: l.dm ? undefined : l.nom, date: m.created_at, texte: debut(m.content), mention: true })),
      ...nonLus.flatMap(({ k, n, l }) => (l.dm ? [{ cle: k, href: l.href, qui: l.dm.other, nom: l.nom, date: l.dm.last_message?.created_at, texte: l.dm.last_message ? debut(l.dm.last_message.content) : nouveaux(n), n }] : [])),
    ]
    return [
      ...pourMoi.sort((a, b) => (b.date ?? '').localeCompare(a.date ?? '')),
      ...nonLus.flatMap(({ k, n, l }) => (l.dm ? [] : [{ cle: k, href: l.href, nom: l.nom, texte: nouveaux(n), n }])),
    ]
  })
  let tout = $state(false)
  const montrees = $derived(tout || aRattraper.length <= VISIBLES + 1 ? aRattraper : aRattraper.slice(0, VISIBLES))

  function toutLu() {
    const keys = [...new Set([...mentions.map((x) => convKeyOf(x.m)), ...nonLus.map((x) => x.k)])]
    const { valider, annuler } = app.toutLire(keys)
    notify.annulable(keys.length > 1 ? `${keys.length} conversations marquées lues.` : 'Conversation marquée lue.', annuler, valider)
  }

  const vocaux = $derived(
    Object.entries(app.voice)
      .filter(([, ps]) => ps.length > 0)
      .map(([id, ps]) => ({ id, ps, info: app.channel(id) }))
      .filter((v): v is typeof v & { info: NonNullable<typeof v.info> } => v.info !== null),
  )

  function depuis(ps: { since?: string }[]): string {
    const t = Math.min(...ps.map((p) => Date.parse(p.since ?? '')).filter((x) => !Number.isNaN(x)))
    if (!Number.isFinite(t)) return ''
    const min = Math.max(0, Math.round((now - t) / 60_000))
    return min < 60 ? `${min} min` : `${Math.floor(min / 60)} h ${String(min % 60).padStart(2, '0')}`
  }

  const dedans = (id: string) => voice.channelId === id && voice.state !== 'idle'

  function rejoindre(serverId: string, channelId: string) {
    router.go(hrefs.channel(serverId, channelId))
    if (!dedans(channelId) && app.can(serverId, 'connect', channelId)) void voice.join(channelId, { muet: !app.can(serverId, 'speak', channelId) })
  }

  const presents = $derived(app.dms.filter((d) => app.presenceOf(d.other.id) !== 'off'))
  const proches = $derived([...presents, ...app.dms.filter((d) => !presents.includes(d))].slice(0, VISIBLES))

  function occupation(id: string): string {
    for (const v of vocaux) if (v.ps.some((p) => p.user_id === id)) return `En vocal · ${v.info.channel.name}`
    return app.activityOf(id) || app.listeningOf(id) || STATUS_LABEL[app.presenceOf(id)]
  }

  const resume = $derived.by(() => {
    const n = mentions.length
    const parts = [
      n ? `${n} mention${n > 1 ? 's' : ''}` : '',
      nonLus.length ? `${nonLus.length} conversation${nonLus.length > 1 ? 's' : ''} non lue${nonLus.length > 1 ? 's' : ''}` : '',
      vocaux.length ? `${vocaux.length} salon${vocaux.length > 1 ? 's vocaux actifs' : ' vocal actif'}` : '',
    ].filter(Boolean)
    return parts.length ? `${parts.join(', ')}. Voici ce qui t'attend.` : 'Rien de neuf pour l\'instant.'
  })

</script>

{#snippet ecrire()}<Bouton icone="edit" onclick={onecrire}>Écrire à quelqu'un</Bouton>{/snippet}
<Entete titre="Accueil" action={app.servers.length ? ecrire : undefined} />

<div class="accueil" use:garderPlace>
  <div class="contenu">
    <div class="salut">
      <span class="v-eyebrow">{date}</span>
      {#if !discussions}
        <h2 class="v-titre">{salut}{#if app.compte.nom}, <span class="v-surl">{app.compte.nom}</span>{/if}.</h2>
      {:else if app.servers.length === 0}
        <h2 class="v-titre">Bienvenue, <span class="v-surl">{app.pseudo}</span>.</h2>
      {:else}
        <h2 class="v-titre">{salut}, <span class="v-surl">{app.pseudo}</span>.</h2>
        <p class="v-mute">{resume}</p>
      {/if}
    </div>

    {#if discussions && app.servers.length === 0}
      <div class="v-empty depart">
        <span class="depart-icone" aria-hidden="true"><Icon name="calque" size={32} /></span>
        <div class="depart-texte">
          <b>Pour commencer</b>
          <p class="v-note">Un serveur, c'est un groupe : ses salons, ses membres, ses photos. Crée le tien, ou rejoins celui d'un ami avec le lien qu'il t'a envoyé.</p>
        </div>
        <Bouton onclick={oncreate}>Créer ou rejoindre un serveur</Bouton>
      </div>
    {/if}

    {#if aRattraper.length || vocaux.length}
      <div class="grille">
        {#if aRattraper.length}
          <section class="v-card carte" aria-labelledby="h-rattraper">
            <div class="carte-tete"><h3 id="h-rattraper" class="grow">À rattraper</h3><button class="v-btn sm ghost" onclick={toutLu}>Tout marquer lu</button></div>
            <ul class="lignes">
              {#each montrees as l (l.cle)}
                <li>
                  <a class="ligne" class:mention={l.mention} href={l.href}>
                    {#if l.qui}<Avatar pseudo={l.qui.pseudo} userId={l.qui.id} serverId={l.qui.serveur ?? ''} />{:else}<span class="ligne-icone" aria-hidden="true"><Icon name="hash" size={16} /></span>{/if}
                    <span class="ligne-corps">
                      <span class="ligne-meta"><span class="v-ell"><b>{l.nom}</b>{#if l.ou}{' '}dans <b>{l.ou}</b>{/if}</span>{#if l.date}<span class="v-mono">{quand(l.date)}</span>{/if}</span>
                      <span class="v-ell" class:v-mute={!l.qui}>{l.texte}</span>
                    </span>
                    {#if l.n}<span class="v-badge rose" aria-label={nouveaux(l.n)}>{l.n}</span>{/if}
                  </a>
                </li>
              {/each}
            </ul>
            {#if montrees.length < aRattraper.length}<button class="v-btn sm ghost suite" onclick={() => (tout = true)}>Voir les {aRattraper.length - montrees.length} autres</button>{/if}
          </section>
        {/if}

        {#if vocaux.length}
          <section class="v-card carte" aria-labelledby="h-moment">
            <div class="carte-tete"><h3 id="h-moment" class="grow">En ce moment</h3><span class="v-tag ok"><Icon name="onde" size={12} />{vocaux.reduce((n, v) => n + v.ps.length, 0)} en vocal</span></div>
            {#each vocaux as v (v.id)}
              {@const musique = app.music[v.id]?.state.meta}
              <div class="vocal">
                <span class="vocal-icone" aria-hidden="true"><Icon name={v.info.channel.kind === 'cinema' ? 'film' : 'vol'} size={20} /></span>
                <span class="ligne-corps">
                  <b class="v-ell">{v.info.channel.name}</b>
                  <span class="v-note v-ell">{v.info.server.name}{depuis(v.ps) ? ` · ${depuis(v.ps)}` : ''}{musique ? ` · ${musique.title}` : ''}</span>
                </span>
                <span class="vocal-gens">
                  {#each v.ps.slice(0, 4) as p (p.user_id)}<Avatar pseudo={p.pseudo} userId={p.user_id} serverId={v.info.server.id} size="sm" speaking={voice.channelId === v.id && !!voice.speaking[p.user_id]} />{/each}
                </span>
              </div>
              <p class="vocal-noms">{enumerer(v.ps.map((p) => app.nomDe(p.user_id, p.pseudo, v.info.server.id)), v.ps.length)}</p>
              <button class="v-btn blk {dedans(v.id) ? 'sec' : 'rose'}" onclick={() => rejoindre(v.info.server.id, v.id)}>
                {dedans(v.id) ? `Ouvrir « ${v.info.channel.name} »` : app.can(v.info.server.id, 'connect', v.id) ? `Rejoindre « ${v.info.channel.name} »` : `Voir « ${v.info.channel.name} »`}
              </button>
            {/each}
          </section>
        {/if}
      </div>
    {/if}

    {#if discussions}<DemandeNotifs />{/if}

    {#if app.servers.length > 0 && !aRattraper.length}
      <EtatVide icone="ok" titre="Tu as tout lu">
        {#snippet action()}{#if reprise}<a class="reprise" href={reprise.href}>Reprendre {reprise.nom}</a>{/if}{/snippet}
      </EtatVide>
    {/if}

    {#if reprendre.elements.length}
      <section class="v-card carte" aria-labelledby="h-reprendre">
        <h3 id="h-reprendre">Reprendre</h3>
        <ul class="gens">
          {#each reprendre.elements as r (r.id)}
            <li>
              <a class="personne" href={r.href}>
                <span class="pastille" aria-hidden="true"><Icon name={r.icone} size={26} /></span>
                <span class="ligne-corps"><b class="v-ell">{r.titre}</b><span class="v-note">{r.detail}</span></span>
              </a>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if services.length}
      <section class="v-card carte" aria-labelledby="h-services">
        <h3 id="h-services">Tes services</h3>
        <ul class="gens">
          {#each services as s (s.id)}
            <li>
              <a class="personne" href={s.href} target={s.externe ? '_blank' : undefined}>
                <span class="pastille" aria-hidden="true"><Icon name={s.icon} size={26} /></span>
                <span class="ligne-corps"><b class="v-ell">{s.label}</b>{#if s.quoi}<span class="v-note v-ell">{s.quoi}</span>{/if}</span>
              </a>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if proches.length && reprendre.pret}
      <section class="v-card carte" aria-labelledby="h-conversations">
        <div class="carte-tete"><h3 id="h-conversations" class="grow">Conversations</h3>{#if presents.length}<span class="v-note">{presents.length} en ligne</span>{/if}</div>
        <ul class="gens">
          {#each proches as d (d.id)}
            <li>
              <a class="personne" href={hrefs.dm(d.id)}>
                <Avatar pseudo={d.other.pseudo} userId={d.other.id} status={app.presenceOf(d.other.id)} />
                <span class="ligne-corps"><b class="v-ell">{app.nomDe(d.other.id, d.other.pseudo)}</b><span class="v-note v-ell">{occupation(d.other.id)}</span></span>
              </a>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

  </div>
</div>

<style>
  .accueil { flex: 1; min-height: 0; overflow: auto; }
  .contenu { display: flex; flex-direction: column; gap: 28px; max-width: 1100px; padding: 32px 40px 48px; }
  .salut { display: flex; flex-direction: column; gap: 6px; }
  .salut h2 { font-size: clamp(32px, 5vw, 44px); }
  .salut p { margin: 0; }
  .reprise { display: inline-flex; align-items: center; min-height: 44px; color: var(--encre); overflow-wrap: anywhere; }
  .depart { flex-direction: row; flex-wrap: wrap; gap: 20px; padding: 20px 24px; text-align: left; }
  .depart-icone { color: var(--rose-texte); }
  .depart-texte { flex: 1 1 260px; display: flex; flex-direction: column; gap: 2px; }
  .depart-texte p, .v-empty p { margin: 0; }
  .grille { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr)); gap: 20px; align-items: start; }
  .carte { display: flex; flex-direction: column; gap: 12px; padding: 18px; }
  .carte-tete { display: flex; align-items: center; gap: 8px; }
  .carte h3 { margin: 0; font-size: 15px; font-weight: 700; }
  .lignes, .gens { margin: 0; padding: 0; list-style: none; }
  .lignes { display: flex; flex-direction: column; gap: 2px; margin: 0 -6px; }
  .ligne, .personne { display: flex; align-items: center; gap: 12px; width: 100%; min-width: 0; padding: 10px 8px; border: 0; border-radius: var(--r-s); background: transparent; color: var(--encre); font: inherit; text-align: left; text-decoration: none; cursor: pointer; transition: background var(--d) var(--sortie); }
  .ligne:hover, .personne:hover { background: var(--papier-2); }
  .ligne.mention { background: var(--rose-doux); }
  .ligne.mention:hover { background: color-mix(in srgb, var(--rose) 60%, var(--rose-doux)); }
  .ligne:focus-visible, .personne:focus-visible { outline: none; box-shadow: var(--anneau); }
  .ligne-corps { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; font-size: 14px; }
  .ligne-meta { display: flex; align-items: baseline; gap: 8px; color: var(--gris); font-size: 14px; }
  .ligne-meta > .v-ell { flex: 1; }
  .ligne-meta b { color: var(--encre); }
  .ligne-icone { display: inline-grid; place-items: center; flex: none; width: 36px; height: 36px; border-radius: var(--r-s); background: var(--papier-2); color: var(--gris); }
  .pastille { --logo-corps: #3a3550; display: grid; place-items: center; flex: none; width: 36px; height: 36px; border-radius: 10px; background: #fde8ef; color: #3a3550; }
  .suite { align-self: flex-start; }
  .vocal-noms { margin: 0; font-size: 14px; overflow-wrap: anywhere; }
  .vocal { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .vocal-icone { display: inline-grid; place-items: center; flex: none; width: 44px; height: 44px; border-radius: 14px; background: var(--rose); color: var(--encre); }
  .vocal-gens { display: flex; align-items: center; gap: 4px; flex: none; }
  .gens { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 200px), 1fr)); gap: 4px; margin: 0 -6px; }
  @media (max-width: 900px) {
    .contenu { padding: 24px 16px 40px; gap: 20px; }
  }
  @media (pointer: coarse) {
    .ligne, .personne { min-height: 44px; }
  }
</style>
