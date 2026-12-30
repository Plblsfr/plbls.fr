<script lang="ts">
  import { jourMoyen, pluriel } from './formats'
  import type { JourDuree } from './sablier'
  import { grilleActivite } from './stats'

  let { activite, aujourdhui }: { activite: JourDuree[]; aujourdhui: string } = $props()
  const COLONNES = 27
  const grille = $derived(grilleActivite(activite, aujourdhui))
  const resume = $derived(pluriel(grille.actifs, 'jour actif', 'jours actifs'))
  const dernier = $derived(grille.cases.findIndex((c) => c.aujourdhui))
  const moities = $derived([0, COLONNES].map((de) => ({ de, cases: grille.cases.slice(de * 7, (de + COLONNES) * 7), mois: grille.mois.slice(de, de + COLONNES).map((m, i) => (i < COLONNES - 2 ? m : '')) })))
  let choisi = $state<number | null>(null)

  function viser(e: PointerEvent, de: number) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    if (!r.width || !r.height) return
    const colonne = Math.max(0, Math.min(COLONNES - 1, Math.floor(((e.clientX - r.left) / r.width) * COLONNES)))
    const rang = Math.max(0, Math.min(6, Math.floor(((e.clientY - r.top) / r.height) * 7)))
    const i = (de + colonne) * 7 + rang
    if (i < grille.cases.length) choisi = i
  }
  function touche(e: KeyboardEvent) {
    const pas = ({ ArrowRight: 7, ArrowLeft: -7, ArrowDown: 1, ArrowUp: -1 } as Record<string, number>)[e.key]
    if (!pas) return
    e.preventDefault()
    choisi = choisi === null ? dernier : Math.max(0, Math.min(dernier, choisi + pas))
  }
</script>

{#if grille.actifs > 0}
  <section class="sab-sec" aria-label="Activité des douze derniers mois">
    <div class="sab-tete">
      <h2 class="sab-h2">Douze derniers mois</h2>
      <p class="sab-note">{resume}</p>
    </div>
    <div class="sab-card">
      <div class="sab-chaleur" role="slider" tabindex="0" aria-label="{resume} du {jourMoyen(grille.du)} au {jourMoyen(aujourdhui)}, une case par jour, une colonne par semaine" aria-valuemin={0} aria-valuemax={dernier} aria-valuenow={choisi ?? dernier} aria-valuetext={grille.cases[choisi ?? dernier]?.titre} onkeydown={touche}>
        {#each moities as m (m.de)}
          <div class="sab-chaleur-moitie">
            <div class="sab-chaleur-jours" aria-hidden="true"><span>Lun</span><span></span><span>Mer</span><span></span><span>Ven</span><span></span><span></span></div>
            <div>
              <div class="sab-chaleur-mois" aria-hidden="true">{#each m.mois as nom, i (i)}<span>{nom}</span>{/each}</div>
              <div class="sab-chaleur-grille" role="img" aria-label="Du {jourMoyen(m.cases[0].jour)} au {jourMoyen(m.cases[m.cases.length - 1].jour)}" onpointerdown={(e) => viser(e, m.de)} onpointermove={(e) => viser(e, m.de)}>
                {#each m.cases as c, i (c.jour)}<i data-n={c.niveau} data-futur={c.futur ? '' : undefined} data-auj={c.aujourdhui ? '' : undefined} class:choisi={choisi === m.de * 7 + i}></i>{/each}
              </div>
            </div>
          </div>
        {/each}
      </div>
      <p class="sab-h3 sab-chaleur-lu" aria-live="polite">{choisi === null ? 'Touche un jour pour voir sa durée.' : grille.cases[choisi]?.titre}</p>
      <div class="sab-tete sab-chaleur-pied">
        <p class="sab-note">Plus la case est rose, plus la journée a compté de temps actif.</p>
        <div class="sab-chaleur-legende" aria-hidden="true"><span>Moins</span><i data-n="0"></i><i data-n="1"></i><i data-n="2"></i><i data-n="3"></i><i data-n="4"></i><span>Plus</span></div>
      </div>
    </div>
  </section>
{/if}
