<script lang="ts">
  import { hrefs } from '../../lib/route.svelte'
  import QuaiCourbe from './QuaiCourbe.svelte'
  import { taille, heure } from './quai'
  import { charge, cibleEvenement, debit, disponibilite, libelleEvenement, pourcent, rafraichirTantQueVisible, resumeSerie, resumeSondes, surveillanceApi, toneSeuil, valeurs, type MetriquesHote, type Sonde } from './surveillance'

  let hote = $state.raw<MetriquesHote | null>(null)
  let sondes = $state.raw<Sonde[] | null>(null)

  async function charger() {
    const [h, s] = await Promise.all([surveillanceApi.hote('1h').catch(() => null), surveillanceApi.sondes().catch(() => null)])
    if (h) hote = h
    if (s) sondes = s.probes
  }
  $effect(() => { void charger(); return rafraichirTantQueVisible(() => void charger(), 15_000) })

  const c = $derived(hote?.current ?? null)
  const fin = $derived(c ? Math.floor(new Date(c.at).getTime() / 1000) : Math.floor(Date.now() / 1000))
  const debut = $derived(fin - 3600)
  const pas = $derived(hote?.step ?? 60)
  const seuils = $derived(hote?.thresholds ?? null)
  const evenements = $derived((hote?.recent_events ?? hote?.events ?? []).slice(0, 6))
  const bilan = $derived(sondes ? resumeSondes(sondes) : null)
  const disque = $derived(c?.disks.toSorted((a, b) => b.percent - a.percent)[0] ?? null)
  const memoirePct = $derived(c && c.memory.total ? (c.memory.used / c.memory.total) * 100 : null)
  const sparkMemoire = $derived(c?.memory.total ? valeurs(hote?.series.memory_used).map((p) => ({ t: p.t, v: (p.v / c.memory.total) * 100 })) : [])
  const tCpu = $derived(toneSeuil(c?.cpu_percent, seuils?.cpu_percent))
  const tMem = $derived(toneSeuil(memoirePct, seuils?.memory_percent))
  const tDisque = $derived(toneSeuil(disque?.percent, seuils?.disk_percent))
  const fmtPct = (v: number) => pourcent(v)
</script>

{#snippet seuil(tone: string, valeur: number | undefined)}
  {#if tone === 'dgr'}<span class="v-tag dgr">Au-dessus du seuil ({pourcent(valeur)})</span>{:else if tone === 'att'}<span class="v-tag att">Proche du seuil ({pourcent(valeur)})</span>{/if}
{/snippet}

{#if hote}
  <section class="qs" aria-labelledby="qs-titre">
    <h2 id="qs-titre" class="plbls-sr-only">Serveur</h2>
    {#if !c}
      <p class="v-note">Premier échantillon de l’hôte en attente.</p>
    {:else}
      <div class="qs-cartes">
        <div class="qs-carte qs-carte--{tCpu}">
          <span class="qs-nom">CPU <span class="qs-detail">· {c.cpus} {c.cpus > 1 ? 'cœurs' : 'cœur'}</span></span>
          <span class="qs-valeur">{pourcent(c.cpu_percent)}</span>
          <QuaiCourbe mini hauteur={40} titre="CPU sur 1 heure : {resumeSerie(hote?.series.cpu_percent, fmtPct)}" series={[{ id: 'cpu', nom: 'CPU', points: valeurs(hote?.series.cpu_percent), couleur: 'var(--rose-fonce)' }]} {debut} {fin} {pas} format={fmtPct} max={100} reperes={seuils ? [{ valeur: seuils.cpu_percent, nom: 'seuil', tone: 'att' }] : []} />
          {@render seuil(tCpu, seuils?.cpu_percent)}
        </div>
        <div class="qs-carte qs-carte--{tMem}">
          <span class="qs-nom">Mémoire <span class="qs-detail">· {pourcent(memoirePct)}</span></span>
          <span class="qs-valeur">{taille(c.memory.used)} <span class="qs-sur">/ {taille(c.memory.total)}</span></span>
          <QuaiCourbe mini hauteur={40} titre="Mémoire sur 1 heure, en pour cent : {resumeSerie(hote?.series.memory_used?.map((p) => ({ ...p, avg: (p.avg / c.memory.total) * 100, max: (p.max / c.memory.total) * 100 })), fmtPct)}" series={[{ id: 'mem', nom: 'Mémoire', points: sparkMemoire, couleur: 'var(--rose-fonce)' }]} {debut} {fin} {pas} format={fmtPct} max={100} reperes={seuils ? [{ valeur: seuils.memory_percent, nom: 'seuil', tone: 'att' }] : []} />
          {#if c.swap.total}<span class="qs-detail">Swap {taille(c.swap.used)} / {taille(c.swap.total)}</span>{/if}
          {@render seuil(tMem, seuils?.memory_percent)}
        </div>
        {#if disque}
          <div class="qs-carte qs-carte--{tDisque}">
            <span class="qs-nom">Disque <span class="qs-detail v-mono">{disque.mount}</span></span>
            <span class="qs-valeur">{taille(disque.used)} <span class="qs-sur">/ {taille(disque.total)}</span></span>
            <div class="qs-jauge" role="meter" aria-label="Disque {disque.mount} occupé" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(disque.percent)} aria-valuetext={pourcent(disque.percent)}>
              <div class="qs-jauge-plein qs-jauge-plein--{tDisque}" style:width="{Math.min(disque.percent, 100)}%"></div>
              {#if seuils}<div class="qs-jauge-seuil" style:left="{seuils.disk_percent}%" title="Seuil {pourcent(seuils.disk_percent)}"></div>{/if}
            </div>
            <span class="qs-detail">{pourcent(disque.percent)} occupé · {taille(disque.available)} libres{c.disks.length > 1 ? ` · ${c.disks.length} disques` : ''}</span>
            {@render seuil(tDisque, seuils?.disk_percent)}
          </div>
        {/if}
        <div class="qs-carte">
          <span class="qs-nom">Charge <span class="qs-detail">· 1, 5, 15 min</span></span>
          <span class="qs-valeur">{charge(c.load[0])} <span class="qs-sur">{charge(c.load[1])} · {charge(c.load[2])}</span></span>
          <QuaiCourbe mini hauteur={40} titre="Charge sur 1 heure : {resumeSerie(hote?.series.load1, charge)}" series={[{ id: 'load', nom: 'Charge 1 min', points: valeurs(hote?.series.load1), couleur: 'var(--rose-fonce)' }]} {debut} {fin} {pas} format={charge} />
        </div>
        <div class="qs-carte">
          <span class="qs-nom">Réseau</span>
          <span class="qs-valeur qs-valeur--duo"><span>↓ {debit(c.network.rx_bytes_per_s)}</span><span>↑ {debit(c.network.tx_bytes_per_s)}</span></span>
          <QuaiCourbe mini hauteur={40} titre="Réseau sur 1 heure, reçu : {resumeSerie(hote?.series.net_rx, debit)} ; envoyé : {resumeSerie(hote?.series.net_tx, debit)}" series={[{ id: 'rx', nom: 'Reçu', points: valeurs(hote?.series.net_rx), couleur: 'var(--rose-fonce)' }, { id: 'tx', nom: 'Envoyé', points: valeurs(hote?.series.net_tx), couleur: 'var(--info)', pointille: true }]} {debut} {fin} {pas} format={debit} />
        </div>
      </div>
    {/if}

    <div class="qs-bas">
      <div class="qs-bloc">
        <h3 class="v-titre qa-petit-titre">Évènements récents</h3>
        {#each evenements as e, i (i)}
          {@const l = libelleEvenement(e)}
          {@const cible = cibleEvenement(e.target)}
          <div class="qs-evt">
            <span class="qa-pastille qa-pastille--{l.tone}" aria-hidden="true"></span>
            <span class="grow">
              <strong>{#if cible.service}<a href={hrefs.quai('service', cible.service)}>{cible.label}</a>{:else if cible.sonde !== null}<a href={hrefs.quai('sondes', String(cible.sonde))}>{cible.label}</a>{:else}{cible.label}{/if}</strong> · {l.titre}
              <span class="qa-petit qs-msg">{e.message}</span>
            </span>
            <time class="qa-petit" datetime={e.at}>{new Date(e.at).toDateString() === new Date().toDateString() ? heure(e.at) : new Date(e.at).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}</time>
          </div>
        {:else}
          <p class="v-note">Aucun évènement de surveillance sur 30 jours.</p>
        {/each}
      </div>
      {#if bilan}
        <a class="qs-bloc qs-sondes" href={hrefs.quai('sondes')}>
          <h3 class="v-titre qa-petit-titre">Disponibilité</h3>
          {#if !bilan.total}
            <span class="v-note">Aucune sonde active.</span>
          {:else}
            <span class="qa-etat"><span class="qa-pastille qa-pastille--{bilan.tone}" aria-hidden="true"></span>{bilan.enPanne ? `${bilan.enPanne} ${bilan.enPanne > 1 ? 'sondes en panne' : 'sonde en panne'} sur ${bilan.total}` : `${bilan.total} ${bilan.total > 1 ? 'sondes disponibles' : 'sonde disponible'}`}</span>
            <span class="qs-valeur">{disponibilite(bilan.moyenne)} <span class="qs-sur">sur 24 h</span></span>
            {#if bilan.certificats}<span class="v-tag att">{bilan.certificats} {bilan.certificats > 1 ? 'certificats expirent' : 'certificat expire'} bientôt</span>{/if}
          {/if}
          <span class="qs-lien">Voir les sondes →</span>
        </a>
      {/if}
    </div>
  </section>
{/if}

<style>
  .qs { display: flex; flex-direction: column; gap: var(--espace-4); }
  .qs-cartes { display: grid; grid-template-columns: repeat(auto-fit, minmax(176px, 1fr)); gap: var(--espace-4); }
  .qs-carte { position: relative; display: flex; flex-direction: column; gap: 8px; min-width: 0; padding: 18px 20px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .qs-carte--att { box-shadow: var(--o1), inset 0 0 0 1px var(--attention); }
  .qs-carte--dgr { box-shadow: var(--o1), inset 0 0 0 2px var(--danger); }
  .qs-nom { font-size: 13px; color: var(--gris); }
  .qs-detail { font-size: 12px; color: var(--gris); }
  .qs-valeur { font-family: var(--f-titre); font-size: 26px; font-weight: 700; line-height: 1.1; font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
  .qs-valeur--duo { display: flex; flex-direction: column; gap: 2px; font-size: 20px; }
  .qs-sur { font-size: 14px; font-weight: 500; color: var(--gris); }
  .qs-jauge { position: relative; height: 8px; margin: 16px 0 14px; border-radius: var(--r-p); background: var(--papier-2); }
  .qs-jauge-plein { height: 8px; border-radius: var(--r-p); background: var(--encre); }
  .qs-jauge-plein--att { background: var(--attention); }
  .qs-jauge-plein--dgr { background: var(--danger); }
  .qs-jauge-seuil { position: absolute; top: -4px; width: 2px; height: 16px; background: var(--gris-2); border-radius: 1px; }
  .qs-carte :global(.v-tag) { align-self: flex-start; }
  .qs-bas { display: flex; flex-wrap: wrap; gap: var(--espace-4); align-items: stretch; }
  .qs-bloc { flex: 999 1 420px; min-width: 0; display: flex; flex-direction: column; gap: 10px; padding: 18px 20px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .qs-sondes { flex: 1 1 240px; color: var(--encre); text-decoration: none; }
  .qs-sondes:hover .qs-lien { text-decoration: underline; }
  .qs-sondes:focus-visible { outline: none; box-shadow: var(--anneau); }
  .qs-lien { margin-top: auto; color: var(--rose-texte); font-weight: 600; font-size: 14px; }
  .qs-evt { display: flex; gap: var(--espace-3); align-items: baseline; padding-top: 8px; border-top: 1px solid var(--trait); font-size: 14px; }
  .qs-evt .qa-pastille { transform: translateY(-1px); }
  .qs-evt a { color: inherit; }
  .qs-msg { display: block; overflow-wrap: anywhere; }
  .qs-evt time { flex: none; white-space: nowrap; }
</style>
