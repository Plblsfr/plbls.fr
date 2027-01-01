<script lang="ts">
  import { Alerte, Attente, Bouton, Courbes, EtatVide, Etiquette, Icon, pluriel, Segments } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import LogoService from '../../components/LogoService.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { sentinelleApi, type Anomalie, type Apercu, type Filtres, type Periode } from './api'
  import { bannir, bannis, peutBannir } from './bannis.svelte'
  import { PAR_ADRESSE, filtresDe, moment, nomService, quand, titre } from './phrases'

  const RAFRAICHIR = 60_000
  const DUREES: Record<Periode, number> = { '24h': 86_400_000, '7d': 7 * 86_400_000 }

  const periode = $derived<Periode>(router.parametre('periode') === '7d' ? '7d' : '24h')
  const apercu = new Lecture<Apercu>(() => sentinelleApi.apercu(periode), 'Impossible de lire l’état des services pour le moment.')

  const vu = $derived(apercu.data)
  const instants = $derived((vu?.points ?? []).map((p) => Date.parse(p.at)))
  const fin = $derived(instants.at(-1) ?? 0)
  const series = $derived([
    { nom: 'Erreurs', valeurs: (vu?.points ?? []).map((p) => p.errors) },
    { nom: 'Accès refusés', valeurs: (vu?.points ?? []).map((p) => p.refused) },
  ])
  const nombre = (n: number) => Math.round(n).toLocaleString('fr-FR')
  const axe = (t: number) => new Date(t).toLocaleString('fr-FR', vu?.period === '7d' ? { weekday: 'short', day: 'numeric' } : { hour: '2-digit', minute: '2-digit' })

  const titreDe = (a: Anomalie) => (a.account ? a.title.replace(a.subject, app.nomDuCompte(a.subject)) : a.title)

  const lignes = (f: Filtres) => hrefs.journal({ niveau: f.level, q: f.q, ip: f.ip, type: f.kind, compte: f.user, source: f.source })

  $effect(() => {
    const charger = () => { if (!document.hidden) void apercu.lire() }
    const minuteur = setInterval(charger, RAFRAICHIR)
    document.addEventListener('visibilitychange', charger)
    return () => { clearInterval(minuteur); document.removeEventListener('visibilitychange', charger) }
  })
  void bannis.lire()
  $effect(() => { periode; untrack(() => void apercu.recommencer()) })
</script>

{#if !vu}
  <Attente erreur={apercu.erreur} reessayer={apercu.lire} />
{:else if !vu.services.length}
  <EtatVide icone="bouclier">Aucun service n’a encore envoyé ses journaux.</EtatVide>
{:else}
  <div class="ad-rang">
    <div role="status" class="ad-grow"><h2 class="ad-phrase" class:danger={vu.anomalies.some((a) => a.active && !a.once)}>{titre(vu.anomalies)}</h2></div>
    <Segments label="Période" valeur={periode} onchange={(v: Periode) => router.regler({ periode: v === '24h' ? '' : v })} options={[{ valeur: '24h', label: '24 heures' }, { valeur: '7d', label: '7 jours' }]} />
  </div>
  {#if apercu.erreur}<Alerte ton="attention">{apercu.erreur}</Alerte>{/if}
  <div class="ad-duo">
    <div class="ad-pile">
      {#if vu.anomalies.length}
        <ul class="ad-carte">
          {#each vu.anomalies as a (a.id)}
            {@const t = titreDe(a)}
            <li class="ad-l">
              <span class="ad-ic" class:dgr={a.active && !a.once}><Icon name="bouclier" size={18} /></span>
              <span class="t"><b>{t}</b><small>{a.detail}{a.detail && '. '}{moment(a)}</small></span>
              <span class="ad-rang">
                {#if PAR_ADRESSE.includes(a.rule) && peutBannir(a.subject)}<Bouton variante="contour" compact danger aria-label="Bannir {a.subject}" onclick={() => bannir(a.subject, a.title.replace(a.subject, '').trim())}>Bannir</Bouton>{/if}
                {#if a.rule !== 'flaw'}<a class="plbls-button plbls-button--contour plbls-button--compact" aria-label="Voir les lignes : {t}" href={lignes(filtresDe(a))}>Voir</a>{/if}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
      <div class="ad-carte pad"><Courbes label="Erreurs et accès refusés" {instants} {series} debut={fin - DUREES[vu.period]} {fin} ecart={vu.step * 2500} formater={nombre} dater={quand} daterAxe={axe} /></div>
      {#if vu.errors.length}
        <section class="ad-col">
          <h2 class="ad-h">Erreurs les plus fréquentes</h2>
          <ul class="ad-carte">
            {#each vu.errors as e (e.source + e.text)}
              <li class="ad-l"><LogoService nom={e.source} /><span class="t"><b>{nomService(e.source)}</b><span class="v-mono code">{e.text}</span></span><Etiquette ton="danger">{nombre(e.count)} fois</Etiquette></li>
            {/each}
          </ul>
        </section>
      {/if}
    </div>
    <section class="ad-col">
      <h2 class="ad-h">Services</h2>
      <ul class="ad-carte">
        {#each vu.services.toSorted((a, b) => b.errors - a.errors) as s (s.source)}
          <li>
            <a class="ad-l b service" href={lignes({ source: s.source })}>
              <LogoService nom={s.source} />
              <span class="t"><b>{nomService(s.source)}</b><small>{pluriel(s.requests, 'requête')}{#if s.refused}, {nombre(s.refused)} refus{/if}{#if s.p95_ms !== null}, 95 % en moins de {nombre(Math.max(1, Math.ceil(s.p95_ms)))} ms{/if}</small></span>
              {#if s.errors}<Etiquette ton="danger">{pluriel(s.errors, 'erreur')}</Etiquette>{/if}<Icon name="droite" size={16} />
            </a>
          </li>
        {/each}
      </ul>
    </section>
  </div>
{/if}

<style>
  .danger { color: var(--danger); }
  .code { color: var(--encre-2); font-size: 14px; }
  .service { flex-wrap: nowrap; padding-block: 7px; }
  .service > .t { flex-basis: 0; }
  li + li > .service { border-top: 1px solid var(--trait); }
</style>
