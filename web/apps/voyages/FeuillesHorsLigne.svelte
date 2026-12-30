<script lang="ts">
  import { Icon, pluriel } from '@plbls/ui-svelte'
  import { hrefVoyages } from './adresses'
  import Apercu from './Apercu.svelte'
  import { depotPour, lireIndex, type VoyageGarde } from './depot'
  import { pointsApercu } from './feuille'
  import { duree, km } from './formats'

  const index = lireIndex()
  const feuilles = index?.voyages ?? []
  let gardes = $state.raw<Record<string, VoyageGarde>>({})
  if (index) void depotPour(index.compte).tous().then((v) => { gardes = Object.fromEntries(v.map((g) => [g.id, g])) })
</script>

<ul>
  {#each feuilles as f (f.id)}
    {@const g = gardes[f.id]}
    <li>
      <a class="hors-ligne-voyage" href={hrefVoyages(f.partage ? 'partage' : 'v', f.id, f.partage ? undefined : 'feuille')}>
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

<style>
  ul { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(280px, 100%), 1fr)); gap: 14px; margin: 0; padding: 0; list-style: none; }
  .hors-ligne-voyage { border-radius: var(--rayon-l); background: var(--surface); color: inherit; text-decoration: none; transition: box-shadow var(--duree); }
  .hors-ligne-voyage { display: flex; flex-direction: column; height: 100%; overflow: hidden; box-shadow: var(--o2); }
  .hors-ligne-voyage:hover { box-shadow: var(--o3); }
  .hors-ligne-apercu { display: grid; place-items: center; aspect-ratio: 72 / 25; background: var(--creme-creux); color: var(--gris); }
  .hors-ligne-voyage-corps { flex: 1; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 14px; padding: 18px 22px 20px; }
  .hors-ligne-voyage-texte { display: flex; flex-direction: column; gap: 4px; min-width: 0; color: var(--encre-2); overflow-wrap: anywhere; }
  .hors-ligne-voyage-titre { font: 700 24px/1.15 var(--font-titre); letter-spacing: -0.03em; color: var(--encre); }
  .hors-ligne-ouvrir { display: inline-flex; align-items: center; gap: 6px; font-weight: 600; }
  .hors-ligne-note { font-size: 14px; line-height: 1.45; color: var(--gris); }
</style>
