<script lang="ts">
  import { Alerte, Attente, Bouton, Courbes, EtatVide, Etiquette, pluriel, Segments } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { sentinelleApi, type Anomalie, type Apercu, type Filtres, type Periode } from './api'
  import Bannis from './Bannis.svelte'
  import { bannir, peutBannir } from './bannis.svelte'
  import Failles from './Failles.svelte'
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

  const lignes = (f: Filtres) => hrefs.journal('services', { niveau: f.level, q: f.q, ip: f.ip, type: f.kind, compte: f.user, source: f.source })

  $effect(() => {
    const charger = () => { if (!document.hidden) void apercu.lire() }
    const minuteur = setInterval(charger, RAFRAICHIR)
    document.addEventListener('visibilitychange', charger)
    return () => { clearInterval(minuteur); document.removeEventListener('visibilitychange', charger) }
  })
  $effect(() => { periode; untrack(() => void apercu.recommencer()) })
</script>

{#if !vu}
  <Attente erreur={apercu.erreur} reessayer={apercu.lire} />
{:else if !vu.services.length}
  <EtatVide icone="bouclier">Aucun service n’a encore envoyé ses journaux.</EtatVide>
{:else}
  <section class="film-section" aria-label="État des services">
    <div class="tete">
      <div role="status"><h2 class="titre" class:danger={vu.anomalies.some((a) => a.active && !a.once)}>{titre(vu.anomalies)}</h2></div>
      <Segments label="Période" valeur={periode} onchange={(v: Periode) => router.regler({ periode: v === '24h' ? '' : v })} options={[{ valeur: '24h', label: '24 heures' }, { valeur: '7d', label: '7 jours' }]} />
    </div>
    {#if apercu.erreur}<Alerte ton="attention">{apercu.erreur}</Alerte>{/if}
    {#if vu.anomalies.length}
      <ul class="lignes">
        {#each vu.anomalies as a (a.id)}
          {@const t = titreDe(a)}
          <li class:active={a.active && !a.once}>
            <span class="texte"><strong>{t}</strong><span class="v-note">{a.detail}{a.detail && '. '}{moment(a)}</span></span>
            {#if PAR_ADRESSE.includes(a.rule) && peutBannir(a.subject)}<Bouton variante="contour" compact danger aria-label="Bannir {a.subject}" onclick={() => bannir(a.subject, a.title.replace(a.subject, '').trim())}>Bannir</Bouton>{/if}
            {#if a.rule !== 'flaw'}<a class="plbls-button plbls-button--contour plbls-button--compact" aria-label="Voir les lignes : {t}" href={lignes(filtresDe(a))}>Voir</a>{/if}
          </li>
        {/each}
      </ul>
    {/if}
    <Courbes label="Erreurs et accès refusés" {instants} {series} debut={fin - DUREES[vu.period]} {fin} ecart={vu.step * 2500} formater={nombre} dater={quand} daterAxe={axe} />
  </section>

  {#if vu.errors.length}
    <section class="film-section">
      <h2>Erreurs les plus fréquentes</h2>
      <ul class="lignes">
        {#each vu.errors as e (e.source + e.text)}
          <li><span class="texte"><strong>{nomService(e.source)}</strong><span class="v-mono code">{e.text}</span></span><Etiquette ton="danger">{nombre(e.count)} fois</Etiquette></li>
        {/each}
      </ul>
    </section>
  {/if}

  <section class="film-section">
    <h2>Services</h2>
    <ul class="lignes">
      {#each vu.services as s (s.source)}
        <li>
          <span class="texte">
            <strong>{nomService(s.source)}</strong>
            <span class="v-note">{pluriel(s.requests, 'requête')}{#if s.refused}{' '}· {nombre(s.refused)} refus{/if}{#if s.p95_ms !== null}{' '}· 95 % en moins de {nombre(Math.max(1, Math.ceil(s.p95_ms)))} ms{/if}</span>
          </span>
          {#if s.errors}<Etiquette ton="danger">{pluriel(s.errors, 'erreur')}</Etiquette>{/if}
          <a class="plbls-button plbls-button--contour plbls-button--compact" aria-label="Voir les lignes de {nomService(s.source)}" href={lignes({ source: s.source })}>Voir</a>
        </li>
      {/each}
    </ul>
  </section>

  <Bannis />
  <Failles />
{/if}

<style>
  .tete { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--espace-3); }
  .titre { margin: 0; font: 700 26px/1.2 var(--f-titre); }
  .titre.danger { color: var(--danger); }
  .lignes { margin: 0; padding: 0; overflow: hidden; list-style: none; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .lignes > li { display: flex; align-items: center; gap: var(--espace-3); padding: var(--espace-3) var(--espace-4); }
  .lignes > li + li { border-top: 1px solid var(--trait); }
  .lignes > li.active { background: var(--danger-fond); }
  .texte { display: flex; flex: 1; flex-direction: column; min-width: 0; overflow-wrap: anywhere; }
  .code { color: var(--encre-2); font-size: 14px; }
</style>
