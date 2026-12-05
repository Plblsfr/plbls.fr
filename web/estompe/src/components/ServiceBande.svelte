<script lang="ts">
  import Icon, { type IconName } from './Icon.svelte'
  import { router, hrefs } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'
  import { notify } from '../lib/ui'
  import { adminSection } from '../lib/admin'
  import { menuFrom, type MenuItem } from '../lib/ctxmenu.svelte'
  import { films } from '../sections/entracte/films.svelte'
  import { entracte } from '../sections/entracte/entracte.svelte'
  import { horsLigne } from '../sections/entracte/telechargements.svelte'
  import { rubriqueActive, rubriques } from '../sections/entracte/entracte'
  import { collection, lecteur } from '../sections/sillon/sillon.svelte'
  import { lienSillonActif, liensSillon, QUALITES, type Qualite } from '../sections/sillon/sillon'
  import { sablier } from '../sections/sablier/sablier.svelte'
  import { lienSablierActif, liensSablier } from '../sections/sablier/sablier'
  import { LIENS_REGIE } from '../sections/regie/regie'
  import { liensQuai, lienQuaiActif } from '@plbls/quai-ui'
  import { ONGLETS, ongletActif, vueDe } from '../sections/tirelire/vues'
  import { LIENS as LIENS_GRIFFON, lienActif as lienGriffonActif, vueDe as vueGriffon } from '../sections/griffon/vues'

  let { onmenu }: { onmenu: () => void } = $props()

  type Lien = { href: string; label: string; actif: boolean; compte?: number; alerte?: boolean; nouveau?: string; outil?: boolean }
  type Service = { titre: string; icon: IconName; liens: Lien[]; large?: boolean }

  const route = $derived(router.current)

  const service = $derived.by<Service | undefined>(() => {
    const r = route
    if (r.name === 'films' && !(r.section === 'watch' && r.id)) {
      return { titre: 'Entracte', icon: 'clap', liens: rubriques(app.entracteMe?.permissions, films, horsLigne.liste.length).map((l) => ({ href: hrefs.films(l.id), label: l.label, actif: rubriqueActive(l.id, r.section), compte: l.count, alerte: l.alerte })) }
    }
    if (r.name === 'musique') {
      return { titre: 'Sillon', icon: 'note', liens: app.musique ? liensSillon(app.sillonMe?.permissions).map((l) => ({ href: hrefs.musique(l.id), label: l.label, actif: lienSillonActif(l.id, r.section) })) : [] }
    }
    if (r.name === 'stats') {
      const liens = liensSablier(sablier.nonVus, !!app.sablierMe?.permissions.admin)
      return { titre: 'Stats', icon: 'sablier', liens: liens.map((l) => ({ href: hrefs.stats(l.id), label: l.label, actif: lienSablierActif(l.id, r.section, liens), nouveau: l.nouveau })) }
    }
    if (r.name === 'tirelire') {
      const actif = ongletActif(vueDe(r.section, r.id))
      return { titre: 'Tirelire', icon: 'tirelire', large: true, liens: ONGLETS.map((o) => ({ href: o.href, label: o.label, actif: actif === o.id })) }
    }
    if (r.name === 'griffon') {
      const actif = lienGriffonActif(vueGriffon(r.section, r.id))
      return { titre: 'Griffon', icon: 'griffon', liens: LIENS_GRIFFON.map((l) => ({ href: l.href, label: l.label, actif: actif === l.id })) }
    }
    if (r.name === 'voyages') {
      return { titre: 'Voyages', icon: 'voiture', liens: [{ href: hrefs.voyages(), label: 'Voyages', actif: r.section !== 'vehicules' }, { href: hrefs.voyages('vehicules'), label: 'Véhicules', actif: r.section === 'vehicules' }] }
    }
    if (r.name === 'regie') {
      return { titre: 'Régie', icon: 'curseurs', liens: LIENS_REGIE.map((l) => ({ href: hrefs.regie(l.id), label: l.label, actif: r.section === l.id })) }
    }
    if (r.name === 'quai') {
      return { titre: 'Quai', icon: 'boite', liens: liensQuai(app.quai).map((l) => ({ href: hrefs.quai(l.id), label: l.label, actif: lienQuaiActif(l.id, r.section) })) }
    }
    if (r.name === 'admin') {
      const ici = adminSection(r.section, app.adminSections)
      return { titre: 'Administration', icon: 'bouclier', liens: app.adminSections.map((s) => ({ href: hrefs.admin(s.id), label: s.label.charAt(0).toUpperCase() + s.label.slice(1), actif: ici === s.id })) }
    }
    return undefined
  })

  const sillonPlaylist = $derived(route.name === 'musique' && (route.section === 'playlist' || route.section === 'likes'))
  const creerPlaylist = () => void collection.creer().then((p) => { if (p) router.go(hrefs.musique('playlist', p.id)) })
  const menuPlaylists = (): MenuItem[] => [
    { label: 'Titres likés', run: () => router.go(hrefs.musique('likes')) },
    ...collection.playlists.map((p) => ({ label: p.name, checked: route.name === 'musique' && route.section === 'playlist' && route.id === p.id, run: () => router.go(hrefs.musique('playlist', p.id)) })),
    { label: 'Nouvelle playlist', sep: true, run: creerPlaylist },
  ]
  const changerQualite = (q: Qualite) => void lecteur.changerQualite(q).then(() => notify.ok('Qualité de lecture enregistrée.')).catch((e) => notify.error(e, 'La qualité n’a pas pu être changée'))
  const menuQualite = (): MenuItem[] => QUALITES.map((q) => ({ label: q.label, checked: (lecteur.qualite ?? 'originale') === q.id, run: () => changerQualite(q.id) }))
  const notifier = async () => {
    if (await entracte.enablePush().catch(() => false)) notify.ok('Tu seras prévenu de l’avancée de tes demandes.')
    else notify.fail('Les notifications ne sont pas disponibles sur cet appareil ou ont été refusées.')
  }
</script>

{#if service}
  <header class="svc">
    <div class="svc-tete">
      <button class="ib burger" onclick={onmenu} aria-label="Menu"><Icon name="menu" /></button>
      <span class="svc-ico" aria-hidden="true"><Icon name={service.icon} size={17} /></span>
      <p class="svc-titre truncate">{service.titre}</p>
      {#if route.name === 'films' && app.entracteMe?.permissions.request && entracte.push === 'off'}
        <button class="ib" onclick={() => void notifier()} aria-label="Être prévenu de mes demandes" title="Être prévenu de mes demandes"><Icon name="cloche" size={18} /></button>
      {/if}
      {#if route.name === 'musique' && app.musique}
        <button class="ib" onclick={(e) => menuFrom(e.currentTarget, menuQualite())} aria-haspopup="menu" aria-label="Qualité de lecture" title="Qualité de lecture"><Icon name="curseurs" size={18} /></button>
      {/if}
    </div>
    {#if service.liens.length > 1}
      <nav class="svc-onglets" class:svc-onglets--large={service.large} aria-label={service.titre}>
        {#each service.liens as l (l.href)}
          <a class="svc-onglet" class:svc-outil={l.outil} href={l.href} aria-current={l.actif ? 'page' : undefined}>
            {l.label}
            {#if l.alerte && l.compte}<span class="pip" aria-label="{l.compte} en attente">{l.compte > 99 ? '99+' : l.compte}</span>
            {:else if l.compte}<span class="svc-compte">{l.compte}</span>{/if}
            {#if l.nouveau}<span class="sab-pip" role="img" aria-label={l.nouveau}></span>{/if}
          </a>
        {/each}
        {#if route.name === 'musique' && app.musique}
          <button class="svc-onglet" class:svc-ici={sillonPlaylist} onclick={(e) => menuFrom(e.currentTarget, menuPlaylists())} aria-haspopup="menu">Playlists<Icon name="bas" size={14} /></button>
        {/if}
      </nav>
    {/if}
  </header>
{/if}

<style>
  .svc { flex: none; display: flex; flex-direction: column; padding: env(safe-area-inset-top) var(--espace-6) 0; background: var(--papier-2); box-shadow: inset 0 -1px 0 var(--trait); }
  .svc-tete { display: flex; align-items: center; gap: 10px; min-height: 56px; }
  .svc-ico { display: grid; place-items: center; flex: none; width: 30px; height: 30px; border-radius: var(--r-s); background: var(--rose); color: var(--encre); }
  .svc-titre { flex: 1; min-width: 0; margin: 0; font-family: var(--f-titre); font-size: 18px; font-weight: 700; letter-spacing: -0.03em; }
  .svc-onglets { display: flex; gap: 24px; margin: 0 calc(-1 * var(--espace-6)); padding: 0 var(--espace-6); overflow-x: auto; scrollbar-width: none; }
  .svc-onglet { position: relative; flex: none; display: inline-flex; align-items: center; gap: 6px; min-height: 44px; padding: 0; border: 0; background: transparent; color: var(--gris); font: inherit; font-size: 14.5px; font-weight: 600; white-space: nowrap; text-decoration: none; cursor: pointer; transition: color var(--d) var(--sortie); }
  .svc-onglet::after { content: ''; position: absolute; left: -2px; right: -2px; bottom: 0; height: 3px; border-radius: 3px 3px 0 0; background: transparent; }
  .svc-onglet:hover { color: var(--encre); }
  .svc-onglet:focus-visible { outline: none; box-shadow: var(--anneau-in); border-radius: var(--r-xs); }
  .svc-onglet[aria-current='page'], .svc-ici { color: var(--encre); }
  .svc-onglet[aria-current='page']::after, .svc-ici::after { background: var(--rose-fonce); }
  .svc-outil:not(.svc-outil ~ .svc-outil) { margin-left: 8px; }
  .svc-outil:not(.svc-outil ~ .svc-outil)::before { content: ''; position: absolute; left: -17px; top: 14px; bottom: 14px; width: 1px; background: var(--trait-fort); }
  .svc-compte { font-family: var(--f-mono); font-size: 11.5px; font-weight: 500; color: var(--gris); }
  @media (max-width: 720px) { .svc-onglets--large { display: none; } }
  @media (max-width: 900px) {
    .svc { padding-left: var(--espace-2); padding-right: var(--espace-3); }
    .svc-tete { gap: 6px; }
    .svc-onglets { gap: 22px; margin: 0 calc(-1 * var(--espace-3)) 0 calc(-1 * var(--espace-2)); padding: 0 var(--espace-4); }
  }
</style>
