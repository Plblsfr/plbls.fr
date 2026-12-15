<script lang="ts">
  import { Icon, Bouton } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { hrefs, router } from '../lib/route.svelte'
  import { platform } from '../lib/platform'
  import { ESPACE_IA } from '../sections/ia/ia'
  import FeuilleDeRoute from '../sections/escale/FeuilleDeRoute.svelte'
  import { depotPour, lireIndex, type VoyageGarde } from '../sections/escale/depot'

  const r = $derived(router.current)
  const index = lireIndex()
  const feuilles = index?.voyages ?? []
  const feuilleId = $derived(r.name === 'voyages' && (r.section === 'v' || r.section === 'partage') && r.id ? r.id : null)
  let garde = $state.raw<VoyageGarde | null>(null)
  let introuvable = $state(false)

  $effect(() => {
    const id = feuilleId
    garde = null
    introuvable = false
    if (!id || !index) return
    void depotPour(index.compte).lire(id).then((v) => { if (feuilleId === id) { garde = v; introuvable = !v } })
  })
</script>

{#if feuilleId && garde}
  <div class="voy-page"><div class="voy-page-col voy-page-col--large"><FeuilleDeRoute voyage={garde} gardeAt={garde.garde_at} retour={hrefs.voyages()} /></div></div>
{:else}
  <div class="hors-ligne">
    <header class="main-head film-head">
      <h1>Hors ligne</h1>
      <span class="grow"></span>
      <Bouton variante="contour" compact onclick={() => app.boot()}><Icon name="actualise" size={16} /> Se reconnecter</Bouton>
      {#if platform.ia}<Bouton variante="discret" compact icone="etincelle" onclick={() => router.go(hrefs.space(ESPACE_IA))}>IA locale</Bouton>{/if}
    </header>
    <p class="v-note hors-ligne-note">Estompe n’arrive pas à joindre le serveur.{feuilles.length ? ' Tes feuilles de route restent consultables.' : ''}</p>
    {#if feuilleId && introuvable}<p class="v-note hors-ligne-note" role="status">Ce voyage n’est pas enregistré sur cet appareil.</p>{/if}
    {#if feuilles.length}
      <section class="hors-ligne-feuilles" aria-labelledby="hors-ligne-feuilles">
        <h2 id="hors-ligne-feuilles">Feuilles de route</h2>
        <ul>
          {#each feuilles as f (f.id)}
            <li><a class="voy-garde" href={hrefs.voyages(f.partage ? 'partage' : 'v', f.id, f.partage ? undefined : 'feuille')}><Icon name="voiture" size={18} /><span class="grow">{f.titre}</span><span class="voy-lab">enregistrée le {new Date(f.garde_at).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long' })}</span></a></li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
{/if}

<style>
  .hors-ligne { min-height: 100dvh; display: flex; flex-direction: column; }
  .hors-ligne-note { padding: 0 var(--espace-4); }
  .hors-ligne-feuilles { display: flex; flex-direction: column; gap: var(--espace-2); padding: var(--espace-2) var(--espace-4); }
  .hors-ligne-feuilles h2 { margin: 0; font: 700 18px var(--font-titre); }
  .hors-ligne-feuilles ul { display: flex; flex-direction: column; gap: 4px; margin: 0; padding: 0; list-style: none; }
</style>
