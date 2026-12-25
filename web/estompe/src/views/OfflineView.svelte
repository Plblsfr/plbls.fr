<script lang="ts">
  import { Icon, Bouton, pluriel } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { hrefs, router } from '../lib/route.svelte'
  import { platform } from '../lib/platform'
  import { ESPACE_IA } from '../sections/ia/ia'
  import Apercu from '../sections/escale/Apercu.svelte'
  import { escaleOn } from '../sections/escale/api'
  import FeuilleDeRoute from '../sections/escale/FeuilleDeRoute.svelte'
  import { depotPour, lireIndex, type VoyageGarde } from '../sections/escale/depot'
  import { pointsApercu } from '../sections/escale/feuille'
  import { duree, km } from '../sections/escale/formats'

  const r = $derived(router.current)
  const index = lireIndex()
  const feuilles = index?.voyages ?? []
  const feuilleId = $derived(r.name === 'voyages' && (r.section === 'v' || r.section === 'partage') && r.id ? r.id : null)
  let gardes = $state.raw<Record<string, VoyageGarde> | null>(null)
  let echec = $state(false)
  let occupe = $state(false)
  const garde = $derived(feuilleId ? gardes?.[feuilleId] : undefined)

  if (index) void depotPour(index.compte).tous().then((v) => { gardes = Object.fromEntries(v.map((g) => [g.id, g])) })
  else gardes = {}

  async function reconnecter() {
    echec = false
    occupe = true
    await app.reconnecter()
    occupe = false
    echec = app.phase === 'offline'
  }
</script>

{#if garde}
  <div class="voy-page hors-ligne-feuille"><div class="voy-page-col voy-page-col--large"><FeuilleDeRoute voyage={garde} gardeAt={garde.garde_at} retour={hrefs.voyages()} /></div></div>
{:else}
  <div class="hors-ligne">
    <header class="main-head hors-ligne-barre"><Icon name="plbls" size={22} /><span>Plbls</span></header>
    <main class="hors-ligne-corps" class:hors-ligne-corps--long={feuilles.length > 2}>
      <section class="hors-ligne-etat">
        <span class="hors-ligne-loup" aria-hidden="true">
          <Icon name="plbls" size={136} />
          <svg viewBox="0 0 256 256"><path d="M86 130Q96 140 106 130M150 130Q160 140 170 130" /></svg>
        </span>
        <h1>Hors ligne</h1>
        <p>Plbls n’arrive pas à joindre le serveur. {#if feuilles.length}Ce que tu as enregistré ici reste consultable.{:else if escaleOn()}Aucune feuille de route n’est enregistrée sur cet appareil.{/if}</p>
        {#if feuilleId && gardes}<p role="status">Ce voyage n’est pas enregistré sur cet appareil.</p>{/if}
        <Bouton {occupe} onclick={reconnecter}><Icon name="actualise" size={18} />{occupe ? 'Connexion…' : 'Se reconnecter'}</Bouton>
        <p class="hors-ligne-note" role="status">{echec ? 'Toujours pas de réponse du serveur. Réessaie dans un moment.' : 'Plbls se reconnecte tout seul dès que le réseau revient.'}</p>
      </section>
      {#if feuilles.length || platform.ia}
        <section class="hors-ligne-dispo" aria-labelledby="hors-ligne-dispo">
          <h2 id="hors-ligne-dispo">Disponible sur cet appareil</h2>
          {#if feuilles.length}
            <ul>
              {#each feuilles as f (f.id)}
                {@const g = gardes?.[f.id]}
                <li>
                  <a class="hors-ligne-voyage" href={hrefs.voyages(f.partage ? 'partage' : 'v', f.id, f.partage ? undefined : 'feuille')}>
                    <span class="hors-ligne-apercu">{#if g?.calcul}<Apercu trace={g.calcul.apercu} points={pointsApercu(g)} label="Aperçu de l’itinéraire {f.titre}" largeur={720} hauteur={250} />{:else}<Icon name="voiture" size={40} />{/if}</span>
                    <span class="hors-ligne-voyage-corps">
                      <span class="hors-ligne-voyage-texte">
                        <span class="hors-ligne-voyage-titre">{f.titre}</span>
                        {#if g?.calcul}<span>{km(g.calcul.totaux.distance_m)} · {pluriel(g.calcul.jours.length, 'jour')} · {duree(g.calcul.totaux.duree_conduite_s)} de route</span>{/if}
                        <span class="hors-ligne-note">Enregistrée le {new Date(f.garde_at).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long' })}</span>
                      </span>
                      <span class="hors-ligne-ouvrir">Ouvrir la feuille de route <Icon name="droite" size={18} /></span>
                    </span>
                  </a>
                </li>
              {/each}
            </ul>
          {/if}
          {#if platform.ia}
            <a class="hors-ligne-ia" href={hrefs.space(ESPACE_IA)}>
              <Icon name="ia" size={36} />
              <span class="grow"><strong>IA locale</strong><span class="hors-ligne-note">Tourne sur cet ordinateur, sans réseau.</span></span>
              <Icon name="droite" size={18} />
            </a>
          {/if}
        </section>
      {/if}
    </main>
  </div>
{/if}

<style>
  .hors-ligne-feuille { height: 100%; }
  .hors-ligne { height: 100%; display: flex; flex-direction: column; overflow-y: auto; }
  .hors-ligne-barre { box-shadow: none; font-size: 14px; font-weight: 600; }
  .hors-ligne-corps { flex: 1 0 auto; display: flex; flex-wrap: wrap; align-items: center; align-content: center; justify-content: center; gap: 48px 88px; width: 100%; max-width: 1160px; margin: 0 auto; padding: 24px 32px 72px; }
  .hors-ligne-etat { flex: 1 1 280px; max-width: 340px; display: flex; flex-direction: column; align-items: flex-start; gap: 18px; }
  .hors-ligne-etat p { margin: 0; font-size: 16px; line-height: 1.5; color: var(--encre-2); text-wrap: pretty; }
  .hors-ligne-etat h1 { margin: 0; font: 700 44px/1.05 var(--font-titre); letter-spacing: -0.03em; }
  .hors-ligne-corps--long { align-items: flex-start; align-content: flex-start; }
  .hors-ligne-corps--long .hors-ligne-etat { position: sticky; top: 24px; }
  .hors-ligne-loup { position: relative; }
  .hors-ligne-loup :global(circle) { display: none; }
  .hors-ligne-loup > svg { position: absolute; inset: 0; width: 100%; height: 100%; fill: none; stroke: #101010; stroke-width: 5; stroke-linecap: round; }
  .hors-ligne-etat .hors-ligne-note, .hors-ligne-note { font-size: 14px; line-height: 1.45; color: var(--gris); }
  .hors-ligne-dispo { flex: 999 1 420px; min-width: 0; display: flex; flex-direction: column; gap: 14px; }
  .hors-ligne-dispo h2 { margin: 0; font: 700 20px/1.2 var(--font-titre); letter-spacing: -0.03em; }
  .hors-ligne-dispo ul { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(280px, 100%), 1fr)); gap: 14px; margin: 0; padding: 0; list-style: none; }
  .hors-ligne-voyage, .hors-ligne-ia { border-radius: var(--rayon-l); background: var(--surface); color: inherit; text-decoration: none; transition: box-shadow var(--duree); }
  .hors-ligne-voyage { display: flex; flex-direction: column; height: 100%; overflow: hidden; box-shadow: var(--o2); }
  .hors-ligne-voyage:hover, .hors-ligne-ia:hover { box-shadow: var(--o3); }
  .hors-ligne-apercu { display: grid; place-items: center; aspect-ratio: 72 / 25; background: var(--creme-creux); color: var(--gris); }
  .hors-ligne-voyage-corps { flex: 1; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 14px; padding: 18px 22px 20px; }
  .hors-ligne-voyage-texte { display: flex; flex-direction: column; gap: 4px; min-width: 0; color: var(--encre-2); overflow-wrap: anywhere; }
  .hors-ligne-voyage-titre { font: 700 24px/1.15 var(--font-titre); letter-spacing: -0.03em; color: var(--encre); }
  .hors-ligne-ouvrir { display: inline-flex; align-items: center; gap: 6px; font-weight: 600; }
  .hors-ligne-ia { display: flex; align-items: center; gap: 14px; min-height: 72px; padding: 12px 18px 12px 16px; box-shadow: var(--o1); }
  .hors-ligne-ia > .grow { display: flex; flex-direction: column; gap: 2px; }
  .hors-ligne-ia strong { font-size: 16px; font-weight: 600; }
  @media (max-width: 900px) {
    .hors-ligne-barre { padding-left: 20px; }
    .hors-ligne-corps--long .hors-ligne-etat { position: static; }
    .hors-ligne-corps { flex-direction: column; flex-wrap: nowrap; align-items: stretch; justify-content: flex-start; gap: 32px; padding: 8px 20px 32px; }
    .hors-ligne-etat, .hors-ligne-dispo { flex: none; max-width: none; }
    .hors-ligne-etat { gap: 14px; }
    .hors-ligne-etat :global(.plbls-button) { width: 100%; min-height: 48px; }
    .hors-ligne-etat h1 { font-size: 34px; }
    .hors-ligne-loup { width: 88px; height: 88px; }
    .hors-ligne-loup :global(.icon) { width: 100%; height: 100%; }
  }
</style>
