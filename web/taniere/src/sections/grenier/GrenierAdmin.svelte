<script lang="ts">
  import { Alerte, Attente, Courbes, EtatVide, Icon, MiniCourbe, Segments } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { grenierApi } from './api'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { cartes, pire, SILENCE_S, temps, titre, type NasHistorique, type NasPeriode, type NasReleve, type NasTon } from './nas'

  const RAFRAICHIR = 60_000
  const DUREES: Record<NasPeriode, number> = { '24h': 86_400_000, '30d': 30 * 86_400_000 }
  const TONS: Record<NasTon, string> = { ok: 'Correct', attention: 'À surveiller', danger: 'Critique' }

  let periode = $state<NasPeriode>('24h')
  let ouverts = $state<Record<string, boolean>>({})
  let lu = $state(Date.now())
  let maintenant = $state(Date.now())
  const releve = new Lecture<NasReleve>(async () => {
    const r = await grenierApi.derniere()
    lu = maintenant = Date.now()
    return r
  }, 'Impossible de lire l’état du NAS pour le moment.')
  const historique = new Lecture<NasHistorique>(() => grenierApi.historique(periode), 'Impossible de lire les courbes du NAS pour le moment.')

  const mesure = $derived(releve.data?.measurement ?? null)
  const age = $derived((releve.data?.age ?? 0) + Math.max(0, Math.round((maintenant - lu) / 1000)))
  const muet = $derived(age > SILENCE_S)
  const liste = $derived(mesure ? cartes(mesure) : [])
  const ton = $derived<NasTon>(muet ? 'danger' : pire(liste.map((c) => c.ton)))
  const points = $derived(historique.data?.points ?? [])
  const instants = $derived(points.map((p) => new Date(p.at).getTime()))
  const ecart = $derived((historique.data?.step ?? 0) * 2500)
  const fin = $derived(Math.max(maintenant, instants.at(-1) ?? 0))
  const debut = $derived(Math.min(fin - DUREES[historique.data?.period ?? periode], instants[0] ?? Infinity))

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
    <div class="nas-tete">
      <div role="status">
        <h2 class="nas-titre {ton}">{muet ? `Aucune mesure depuis ${temps(age)}` : titre(liste)}</h2>
        <span class="v-note">Dernière mesure : {date(releve.data.received_at ?? '')}</span>
      </div>
      <Segments label="Période" bind:valeur={periode} options={[{ valeur: '24h', label: '24 heures' }, { valeur: '30d', label: '30 jours' }]} />
    </div>
    {#if releve.erreur}<Alerte ton="attention">{releve.erreur}</Alerte>{/if}
    {#if historique.erreur}<Alerte ton="attention">{historique.erreur}</Alerte>{/if}
    <ul class="nas-lignes" class:nas-ancien={muet}>
      {#each liste as c (c.nom)}
        {@const valeurs = c.courbe ? points.map(c.courbe.lire) : []}
        <li class={c.ton}>
          <details open={c.ton !== 'ok'} ontoggle={(e) => (ouverts[c.nom] = e.currentTarget.open)}>
            <summary>
              <span class="nas-nom"><span class="nas-point" aria-hidden="true"></span><span><strong>{c.nom}</strong><span class="nas-etat">{c.raisons[0] ?? TONS[c.ton]}</span></span></span>
              <strong class="nas-valeur">{c.valeur}</strong>
              <span class="nas-trace">
                {#if c.courbe}
                  <MiniCourbe {instants} {valeurs} {debut} {fin} {ecart} seuil={c.courbe.seuil} etendueMin={c.courbe.etendueMin} />
                {:else if mesure.onduleur.batteriePct !== null}
                  <span class="nas-batterie" aria-hidden="true"><span style:width="{mesure.onduleur.batteriePct}%"></span></span>
                {/if}
              </span>
              <Icon name="bas" size={18} />
            </summary>
            <div class="nas-detail">
              <ul>
                {#each c.raisons.slice(1) as r (r)}<li class="nas-raison">{r}</li>{/each}
                {#each c.details as d (d)}<li>{d}</li>{/each}
              </ul>
              {#if c.courbe && ouverts[c.nom]}
                {#if instants.length}
                  <Courbes label={c.courbe.titre} {instants} series={[{ nom: c.courbe.titre, valeurs }]} {debut} {fin} {ecart} formater={c.courbe.formater} dater={date} daterAxe={axe} pasMin={c.courbe.etendueMin / 5} />
                {:else if historique.data}
                  <p class="v-note">Aucune mesure sur cette période.</p>
                {/if}
              {/if}
            </div>
          </details>
        </li>
      {/each}
    </ul>
    <p class="v-note">Les pointillés marquent la limite. Touche une ligne pour voir le détail.</p>
  </section>
{/if}

<style>
  .nas-tete { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--espace-3); }
  .nas-titre { margin: 0; font: 700 26px/1.2 var(--f-titre); }
  .nas-titre.danger { color: var(--danger); }
  .nas-lignes { margin: 0; padding: 0; overflow: hidden; list-style: none; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .nas-lignes.nas-ancien { opacity: 0.6; }
  .nas-lignes > li { --teinte: var(--ok); --serie-1: var(--serie-2); }
  .nas-lignes > li + li { border-top: 1px solid var(--trait); }
  .nas-lignes > li.attention { --teinte: var(--attention); --serie-1: var(--attention); background: var(--attention-fond); }
  .nas-lignes > li.danger { --teinte: var(--danger); --serie-1: var(--danger); background: var(--danger-fond); }
  summary { display: grid; grid-template-columns: minmax(150px, 1fr) 150px minmax(0, 2fr) 18px; align-items: center; gap: var(--espace-2) var(--espace-4); padding: var(--espace-3) var(--espace-4); list-style: none; cursor: pointer; }
  summary::-webkit-details-marker { display: none; }
  summary:focus-visible { outline: none; border-radius: var(--r-l); box-shadow: var(--anneau-in); }
  summary > :global(.icon) { color: var(--gris); transition: transform var(--d) var(--sortie); }
  details[open] > summary > :global(.icon) { transform: rotate(180deg); }
  .nas-nom { display: flex; align-items: center; gap: var(--espace-3); min-width: 0; }
  .nas-nom > span:last-child { display: flex; flex-direction: column; min-width: 0; }
  .nas-nom strong { overflow-wrap: anywhere; }
  .nas-point { flex: none; width: 12px; height: 12px; border-radius: 50%; background: var(--teinte); }
  .nas-etat { font-size: 14px; color: var(--teinte); }
  .nas-valeur { font: 600 20px/1.2 var(--f-titre); }
  .attention .nas-valeur, .danger .nas-valeur { color: var(--teinte); }
  .nas-batterie { display: block; height: 12px; overflow: hidden; border-radius: var(--r-p); background: var(--papier-3); }
  .nas-batterie > span { display: block; height: 100%; background: var(--teinte); }
  .nas-detail { display: flex; flex-direction: column; gap: var(--espace-3); padding: 0 var(--espace-4) var(--espace-4) 40px; }
  .nas-detail ul { display: flex; flex-wrap: wrap; gap: var(--espace-1) var(--espace-5); margin: 0; padding: 0; list-style: none; color: var(--encre-2); }
  .nas-raison { font-weight: 600; color: var(--teinte); }
  @media (max-width: 700px) {
    summary { grid-template-columns: minmax(0, 1fr) auto 18px; }
    .nas-trace { grid-area: 2 / 1 / auto / -1; }
    .nas-detail { padding-left: var(--espace-4); }
  }
</style>
