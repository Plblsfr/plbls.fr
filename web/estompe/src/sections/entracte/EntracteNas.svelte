<script lang="ts">
  import { Alerte, Attente, Courbes, EtatVide, Etiquette, Segments } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { entracteApi } from '../../lib/api'
  import { Lecture } from '../../lib/lecture.svelte'
  import { cartes, courbes, degres, pire, place, SILENCE_S, temps, type NasHistorique, type NasPeriode, type NasReleve, type NasTon } from './nas'

  const RAFRAICHIR = 60_000
  const DUREES: Record<NasPeriode, number> = { '24h': 86_400_000, '30d': 30 * 86_400_000 }
  const TONS: Record<NasTon, string> = { ok: 'Correct', attention: 'À surveiller', danger: 'Critique' }
  const ETATS: Record<NasTon, string> = { ok: 'Tout va bien', attention: 'À surveiller', danger: 'Problème sur le NAS' }

  let periode = $state<NasPeriode>('24h')
  let lu = $state(Date.now())
  let maintenant = $state(Date.now())
  const releve = new Lecture<NasReleve>(async () => {
    const r = await entracteApi.nas()
    lu = maintenant = Date.now()
    return r
  }, 'Impossible de lire l’état du NAS pour le moment.')
  const historique = new Lecture<NasHistorique>(() => entracteApi.nasHistory(periode), 'Impossible de lire les courbes du NAS pour le moment.')

  const mesure = $derived(releve.data?.measurement ?? null)
  const age = $derived((releve.data?.age ?? 0) + Math.max(0, Math.round((maintenant - lu) / 1000)))
  const muet = $derived(age > SILENCE_S)
  const liste = $derived(mesure ? cartes(mesure) : [])
  const ton = $derived<NasTon>(muet ? 'danger' : pire(liste.map((c) => c.ton)))
  const trace = $derived(historique.data ? courbes(historique.data) : null)
  const ecart = $derived((historique.data?.step ?? 0) * 2500)
  const fin = $derived(Math.max(maintenant, trace?.instants.at(-1) ?? 0))
  const debut = $derived(Math.min(fin - DUREES[historique.data?.period ?? periode], trace?.instants[0] ?? Infinity))

  const date = (s: string | number) => new Date(s).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })
  const axe = (t: number) => new Date(t).toLocaleString('fr-FR', historique.data?.period === '30d' ? { day: 'numeric', month: 'short' } : { hour: '2-digit', minute: '2-digit' })

  $effect(() => {
    const charger = () => {
      maintenant = Date.now()
      if (document.hidden) return
      void releve.lire()
      void historique.lire()
    }
    untrack(() => void releve.lire())
    const minuteur = setInterval(charger, RAFRAICHIR)
    document.addEventListener('visibilitychange', charger)
    return () => { clearInterval(minuteur); document.removeEventListener('visibilitychange', charger) }
  })
  $effect(() => { periode; untrack(() => void historique.recommencer()) })
</script>

{#if !releve.data}
  <Attente erreur={releve.erreur} reessayer={releve.lire} />
{:else if !mesure}
  <EtatVide icone="onde">Le NAS n’a encore rien envoyé. Sa première mesure s’affichera ici.</EtatVide>
{:else}
  <section class="film-section" aria-label="État du NAS">
    <div class="nas-etat {ton}" role="status">
      <strong><span class="nas-point" aria-hidden="true"></span>{muet ? `Aucune mesure depuis ${temps(age)}` : ETATS[ton]}</strong>
      <span class="v-note">Dernière mesure : {date(releve.data.received_at ?? '')}</span>
    </div>
    {#if releve.erreur}<Alerte ton="attention">{releve.erreur}</Alerte>{/if}
    <ul class="adm-etat nas-cartes" class:nas-ancien={muet}>
      {#each liste as c (c.nom)}
        <li class="adm-carte">
          <span class="nas-tete"><span class="v-eyebrow">{c.nom}</span><Etiquette ton={c.ton}>{TONS[c.ton]}</Etiquette></span>
          <strong>{c.valeur}</strong>
          {#each c.raisons as r (r)}<span class="nas-raison {c.ton}">{r}</span>{/each}
          {#each c.details as d (d)}<span class="v-note">{d}</span>{/each}
        </li>
      {/each}
    </ul>
  </section>

  <section class="film-section">
    <div class="film-filters">
      <h2 class="v-titre film-filters-title">Historique</h2>
      <Segments label="Période" bind:valeur={periode} options={[{ valeur: '24h', label: '24 heures' }, { valeur: '30d', label: '30 jours' }]} />
    </div>
    {#if !trace}
      <Attente erreur={historique.erreur} reessayer={historique.lire} />
    {:else if !trace.instants.length}
      <EtatVide icone="onde">Aucune mesure sur cette période.</EtatVide>
    {:else}
      <div class="nas-courbe">
        <h3>Températures</h3>
        <Courbes label="Températures" instants={trace.instants} series={trace.temperatures} {debut} {fin} {ecart} formater={degres} dater={date} daterAxe={axe} />
      </div>
      <div class="nas-courbe">
        <h3>Place libre</h3>
        <Courbes label="Place libre" instants={trace.instants} series={trace.libre} {debut} {fin} {ecart} formater={place} dater={date} daterAxe={axe} pasMin={1e10} />
      </div>
    {/if}
  </section>
{/if}

<style>
  .nas-etat { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: var(--espace-1) var(--espace-4); padding: var(--espace-3) var(--espace-4); border-radius: var(--r-l); }
  .nas-etat strong { display: inline-flex; align-items: center; gap: var(--espace-2); font-size: 17px; }
  .nas-etat .v-note { color: inherit; }
  .nas-etat.ok { background: var(--ok-fond); color: var(--ok); }
  .nas-etat.attention { background: var(--attention-fond); color: var(--attention); }
  .nas-etat.danger { background: var(--danger-fond); color: var(--danger); }
  .nas-point { width: 10px; height: 10px; border-radius: 50%; background: currentColor; }
  .nas-cartes { margin: 0; padding: 0; list-style: none; }
  .nas-cartes.nas-ancien { opacity: 0.6; }
  .nas-tete { display: flex; align-items: center; justify-content: space-between; gap: var(--espace-2); }
  .nas-raison { font-size: 14px; font-weight: 600; }
  .nas-raison.attention { color: var(--attention); }
  .nas-raison.danger { color: var(--danger); }
  .nas-courbe { padding: var(--espace-4); border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .nas-courbe h3 { margin: 0 0 var(--espace-2); font-size: 15px; }
</style>
