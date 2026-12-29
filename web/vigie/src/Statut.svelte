<script lang="ts">
  import { Alerte, Bouton, EtatVide, pluriel, Squelette } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import Etat from './Etat.svelte'
  import Frise from './Frise.svelte'
  import { api, calendrier, depuis, disponibilite, parGroupe, quand, type Statut } from './lib'

  let statut = $state.raw<Statut | null>(null)
  let erreur = $state('')

  async function charger() {
    try {
      statut = await api<Statut>('/status')
      erreur = ''
    } catch (e) {
      erreur = (e as Error).message
    }
  }

  onMount(() => {
    charger()
    const t = setInterval(() => { if (!document.hidden) charger() }, 30_000)
    const retour = () => { if (!document.hidden) charger() }
    document.addEventListener('visibilitychange', retour)
    return () => { clearInterval(t); document.removeEventListener('visibilitychange', retour) }
  })

  const pannes = $derived(statut?.monitors.filter((m) => m.state === 'down').length ?? 0)
  const suivis = $derived(statut?.monitors.some((m) => m.state === 'up' || m.state === 'down') ?? false)
</script>

{#if erreur}
  <div class="message">
    <Alerte ton="danger" titre="Mise à jour impossible">
      {erreur}. {#if statut}Les états affichés datent de {quand(statut.updated_at)}.{/if}
      {#snippet action()}<Bouton variante="contour" compact onclick={charger}>Réessayer</Bouton>{/snippet}
    </Alerte>
  </div>
{/if}

{#if !statut}
  {#if !erreur}<div class="attente"><Squelette forme="bloc" nombre={3} hauteur="96px" label="Chargement de l’état des services" /></div>{/if}
{:else if !statut.monitors.length}
  <div class="attente"><EtatVide icone="cible" titre="Aucun service suivi" texte="Les services apparaîtront ici dès qu’une surveillance publique sera ajoutée." /></div>
{:else}
  <div class="bilan" role="status">
    <h1>
      {#if pannes}{pluriel(pannes, 'service')} <span class="v-surl">en panne</span>{:else if suivis}Tout <span class="v-surl">fonctionne</span>{:else}Premières mesures en cours{/if}
    </h1>
  </div>
  <p class="maj">Vérifié en continu, dernière mise à jour à {new Date(statut.updated_at).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}.</p>

  {#each parGroupe(statut.monitors) as g (g.nom)}
    <section>
      {#if g.nom}<h2>{g.nom}</h2>{/if}
      <ul class="lignes v-card">
        {#each g.liste as m (m.id)}
          {@const jours = calendrier(statut.today, m.days, statut.history_days)}
          <li>
            <div class="tete">
              <h3>{m.name}</h3>
              <Etat etat={m.state} />
            </div>
            <Frise nom={m.name} {jours} />
            <p class="chiffres">
              <b>{disponibilite(jours)}</b>&nbsp;sur {pluriel(m.days.length, 'jour')}
              {#if m.state === 'up' && m.latency_ms !== null}<span>répond en {m.latency_ms} ms</span>{/if}
              {#if m.state === 'down' && m.since}<span>en panne depuis {depuis(m.since)}</span>{/if}
            </p>
          </li>
        {/each}
      </ul>
    </section>
  {/each}

  <section>
    <h2>Incidents récents</h2>
    {#if statut.incidents.length}
      <ul class="lignes v-card">
        {#each statut.incidents as i (i.id)}
          <li class="incident">
            <b>{i.name}</b>
            <span>{quand(i.started_at)}</span>
            {#if i.ended_at}<span class="fin">rétabli après {depuis(i.started_at, i.ended_at)}</span>{:else}<span class="etat down fin">en cours depuis {depuis(i.started_at)}</span>{/if}
          </li>
        {/each}
      </ul>
    {:else}
      <p class="v-note">Aucun incident enregistré.</p>
    {/if}
  </section>
{/if}

<style>
  .message { margin-top: 32px; }
  .attente { margin-top: 48px; }
  .bilan { margin-top: clamp(40px, 8vw, 72px); }
  h1 { font-size: clamp(36px, 8vw, 60px); }
  .maj { margin: 12px 0 0; color: var(--gris); }
  section { margin-top: 40px; }
  h2 { margin-bottom: 12px; font-size: 20px; }
  h3 { min-width: 0; margin: 0; overflow-wrap: anywhere; font-family: var(--f-texte); font-size: 16px; font-weight: 600; }
  .lignes { padding: 4px 20px; }
  li { padding: 18px 0; }
  .tete { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 10px; }
  .chiffres { display: flex; flex-wrap: wrap; margin: 4px 0 0; color: var(--gris); font-size: 14px; }
  .chiffres b { color: var(--encre); }
  .chiffres span { margin-left: auto; }
  .incident { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 14px; padding: 12px 0; font-size: 15px; }
  .incident span:not(.etat) { color: var(--gris); font-size: 14px; }
  .fin { margin-left: auto; }
</style>
