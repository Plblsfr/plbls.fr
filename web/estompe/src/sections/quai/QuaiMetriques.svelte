<script lang="ts">
  import Loader from '../../components/Loader.svelte'
  import QuaiCourbe from './QuaiCourbe.svelte'
  import { dateHeure, taille } from './quai'
  import { debit, dureePlage, libelleEvenement, nomOrigine, PLAGES, pourcent, rafraichirTantQueVisible, resumeSerie, santeInfo, surveillanceApi, valeurs, type MetriquesService, type Plage, type SanteService } from './surveillance'

  let { nom }: { nom: string } = $props()

  let plage = $state<Plage>('1h')
  let m = $state.raw<MetriquesService | null>(null)
  let sante = $state.raw<SanteService | null>(null)
  let erreur = $state('')

  async function charger(p: Plage) {
    const [a, b] = await Promise.all([surveillanceApi.metriques(nom, p).catch((e) => { erreur = e instanceof Error ? e.message : String(e); return null }), surveillanceApi.sante(nom).catch(() => null)])
    if (p !== plage) return
    if (a) { m = a; erreur = '' }
    if (b) sante = b
  }
  $effect(() => {
    const p = plage
    void charger(p)
    return rafraichirTantQueVisible(() => void charger(p), p === '1h' || p === '6h' ? 15_000 : 60_000)
  })

  const c = $derived(m?.current ?? null)
  const fin = $derived.by(() => { void m; return Math.floor(Date.now() / 1000) })
  const debut = $derived(fin - dureePlage(m?.range ?? plage))
  const pas = $derived(m?.step ?? 60)
  const s = $derived(m?.series ?? {})
  const etat = $derived(sante ? santeInfo(sante.status) : null)
  const limite = $derived(c?.memory_limit ?? 0)
  const fmtPct = (v: number) => pourcent(v)
  const fmtTaille = (v: number) => taille(v)
</script>

<div class="qm">
  <section class="qa-carte qm-sante" aria-labelledby="qm-titre-sante">
    <div class="qm-tete">
      <h3 id="qm-titre-sante" class="v-titre qa-petit-titre">Santé</h3>
      {#if etat}<span class="v-tag {etat.tone}">{etat.label}</span>{/if}
    </div>
    {#if !sante}
      <p class="v-note">Santé indisponible (Docker injoignable ?).</p>
    {:else}
      <dl class="qm-chiffres">
        <div><dt>Redémarrages</dt><dd>{sante.restart_count}</dd></div>
        <div><dt>Dernier redémarrage</dt><dd>{sante.last_restart_at ? dateHeure(sante.last_restart_at) : '—'}</dd></div>
        <div><dt>Dernier OOM</dt><dd class:qa-rouge={sante.oom_killed}>{sante.last_oom_at ? dateHeure(sante.last_oom_at) : sante.oom_killed ? 'tué faute de mémoire' : 'aucun'}</dd></div>
        <div><dt>Dernier code de sortie</dt><dd class="v-mono">{sante.last_exit_code ?? '—'}</dd></div>
      </dl>
      {#if sante.containers.length}
        <div class="qa-table-cadre qm-table">
          <table class="qa-table">
            <thead><tr><th scope="col">Conteneur</th><th scope="col">Origine</th><th scope="col">État</th><th scope="col">Santé</th><th scope="col">Redémarrages</th><th scope="col">Sortie</th><th scope="col">Démarré</th></tr></thead>
            <tbody>
              {#each sante.containers as k (k.id)}
                <tr>
                  <td class="v-mono">{k.name}</td>
                  <td><span class="v-tag {k.origin === 'legacy' ? 'info' : ''}">{nomOrigine(k.origin)}</span></td>
                  <td><span class="qa-etat"><span class="qa-pastille qa-pastille--{k.state === 'running' ? 'ok' : k.state === 'restarting' ? 'dgr' : ''}" aria-hidden="true"></span>{k.state}</span></td>
                  <td>{k.health ?? '—'}</td>
                  <td>{k.restart_count}{#if k.oom_killed} <span class="v-tag dgr">OOM</span>{/if}</td>
                  <td class="v-mono">{k.exit_code ?? '—'}</td>
                  <td class="qa-petit">{k.started_at ? dateHeure(k.started_at) : '—'}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <p class="v-note">Aucun conteneur pour ce service.</p>
      {/if}
      {#if sante.events.length}
        <details class="qm-evts">
          <summary>Évènements ({sante.events.length})</summary>
          {#each sante.events as e, i (i)}
            {@const l = libelleEvenement(e)}
            <div class="qm-evt"><span class="qa-pastille qa-pastille--{l.tone}" aria-hidden="true"></span><span class="grow">{l.titre}</span><time class="qa-petit" datetime={e.at}>{dateHeure(e.at)}</time></div>
          {/each}
        </details>
      {/if}
    {/if}
  </section>

  <div class="qm-barre">
    <div class="qa-segments" role="group" aria-label="Période">
      {#each PLAGES as p (p.id)}
        <button class="qa-segment" aria-pressed={plage === p.id} onclick={() => (plage = p.id)}>{p.label}</button>
      {/each}
    </div>
    {#if c}<span class="qa-petit">{c.running} {c.running > 1 ? 'conteneurs en marche' : 'conteneur en marche'} · relevé à {new Date(c.at).toLocaleTimeString('fr-FR')}</span>{/if}
  </div>

  {#if !m}
    {#if erreur}<p class="v-note qa-rouge">{erreur}</p>{:else}<Loader />{/if}
  {:else}
    <div class="qm-grille">
      <figure class="qa-carte qm-courbe">
        <figcaption><span class="qm-titre">CPU</span><span class="qm-valeur">{pourcent(c?.cpu_percent)}</span><span class="qa-petit">100 % = un cœur</span></figcaption>
        <QuaiCourbe titre="CPU du service : {resumeSerie(s.cpu_percent, fmtPct)}" series={[{ id: 'cpu', nom: 'CPU', points: valeurs(s.cpu_percent), couleur: 'var(--rose-fonce)' }]} {debut} {fin} {pas} format={fmtPct} />
      </figure>
      <figure class="qa-carte qm-courbe">
        <figcaption><span class="qm-titre">Mémoire</span><span class="qm-valeur">{taille(c?.memory_used)}</span><span class="qa-petit">{limite ? `limite ${taille(limite)}` : 'sans limite'} · hors cache</span></figcaption>
        <QuaiCourbe titre="Mémoire du service : {resumeSerie(s.memory_used, fmtTaille)}" series={[{ id: 'mem', nom: 'Mémoire', points: valeurs(s.memory_used), couleur: 'var(--rose-fonce)' }]} reperes={limite ? [{ valeur: limite, nom: 'limite', tone: 'dgr' }] : []} {debut} {fin} {pas} format={fmtTaille} />
      </figure>
      <figure class="qa-carte qm-courbe">
        <figcaption><span class="qm-titre">Réseau</span><span class="qm-valeur qm-valeur--duo">↓ {debit(c?.network.rx_bytes_per_s)} · ↑ {debit(c?.network.tx_bytes_per_s)}</span>
          <span class="qm-legende"><span><i class="qm-trait" aria-hidden="true"></i>Reçu</span><span><i class="qm-trait qm-trait--pointille" aria-hidden="true"></i>Envoyé</span></span></figcaption>
        <QuaiCourbe titre="Réseau du service, reçu : {resumeSerie(s.net_rx, debit)} ; envoyé : {resumeSerie(s.net_tx, debit)}" series={[{ id: 'rx', nom: 'Reçu', points: valeurs(s.net_rx), couleur: 'var(--rose-fonce)' }, { id: 'tx', nom: 'Envoyé', points: valeurs(s.net_tx), couleur: 'var(--info)', pointille: true }]} {debut} {fin} {pas} format={debit} />
      </figure>
      <figure class="qa-carte qm-courbe">
        <figcaption><span class="qm-titre">E/S disque</span><span class="qm-valeur qm-valeur--duo">lu {debit(c?.block_io.read_bytes_per_s)} · écrit {debit(c?.block_io.write_bytes_per_s)}</span>
          <span class="qm-legende"><span><i class="qm-trait" aria-hidden="true"></i>Lecture</span><span><i class="qm-trait qm-trait--pointille" aria-hidden="true"></i>Écriture</span></span></figcaption>
        <QuaiCourbe titre="E/S disque du service, lecture : {resumeSerie(s.block_read, debit)} ; écriture : {resumeSerie(s.block_write, debit)}" series={[{ id: 'r', nom: 'Lecture', points: valeurs(s.block_read), couleur: 'var(--rose-fonce)' }, { id: 'w', nom: 'Écriture', points: valeurs(s.block_write), couleur: 'var(--info)', pointille: true }]} {debut} {fin} {pas} format={debit} />
      </figure>
    </div>
    {#if c && c.containers.length > 1}
      <div class="qa-table-cadre">
        <table class="qa-table">
          <thead><tr><th scope="col">Conteneur</th><th scope="col">CPU</th><th scope="col">Mémoire</th><th scope="col">Réseau ↓ / ↑</th><th scope="col">Disque lu / écrit</th></tr></thead>
          <tbody>
            {#each c.containers as k (k.id)}
              <tr><td class="v-mono">{k.name} <span class="v-tag {k.origin === 'legacy' ? 'info' : ''}">{nomOrigine(k.origin)}</span></td><td>{pourcent(k.cpu_percent)}</td><td>{taille(k.memory_used)}{k.memory_limit ? ` / ${taille(k.memory_limit)}` : ''}</td><td>{debit(k.network.rx_bytes_per_s)} / {debit(k.network.tx_bytes_per_s)}</td><td>{debit(k.block_io.read_bytes_per_s)} / {debit(k.block_io.write_bytes_per_s)}</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {/if}
</div>

<style>
  .qm { display: flex; flex-direction: column; gap: var(--espace-4); }
  .qm-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; }
  .qm-sante { display: flex; flex-direction: column; gap: 14px; }
  .qm-chiffres { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 12px 20px; margin: 0; }
  .qm-chiffres div { display: flex; flex-direction: column; gap: 2px; }
  .qm-chiffres dt { font-size: 13px; color: var(--gris); }
  .qm-chiffres dd { margin: 0; font-size: 15px; font-weight: 600; }
  .qm-table { box-shadow: none; border: 1px solid var(--trait); }
  .qm-evts summary { cursor: pointer; font-size: 14px; color: var(--encre-2); }
  .qm-evt { display: flex; gap: var(--espace-3); align-items: baseline; padding: 6px 0; border-top: 1px solid var(--trait); font-size: 14px; }
  .qm-barre { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; justify-content: space-between; }
  .qm-grille { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 420px), 1fr)); gap: var(--espace-4); }
  .qm-courbe { display: flex; flex-direction: column; gap: 12px; min-width: 0; margin: 0; }
  .qm-courbe figcaption { display: flex; flex-wrap: wrap; gap: 4px 12px; align-items: baseline; }
  .qm-titre { font-size: 13px; color: var(--gris); width: 100%; }
  .qm-valeur { font-family: var(--f-titre); font-size: 26px; font-weight: 700; font-variant-numeric: tabular-nums; }
  .qm-valeur--duo { font-size: 18px; }
  .qm-legende { display: flex; gap: 12px; font-size: 12px; color: var(--encre-2); margin-left: auto; }
  .qm-legende span { display: inline-flex; gap: 6px; align-items: center; }
  .qm-trait { display: inline-block; width: 16px; height: 2px; border-radius: 1px; background: var(--rose-fonce); }
  .qm-trait--pointille { background: repeating-linear-gradient(90deg, var(--info) 0 5px, transparent 5px 9px); }
</style>
