<script lang="ts">
  import { Attente, Icon } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { offre } from '../../socle/registre'
  import { hrefStats } from './adresses'
  import { messagerie } from '../../socle/messagerie'
  import { pluriel } from './formats'
  import { titre } from './periodes'
  import SablierActivite from './SablierActivite.svelte'
  import SablierAnnonce from './SablierAnnonce.svelte'
  import SablierAttente from './SablierAttente.svelte'
  import SablierCarte from './SablierCarte.svelte'
  import SablierPeriode, { suivrePeriode } from './SablierPeriode.svelte'
  import SablierMedaille from './SablierMedaille.svelte'
  import SablierSerieJours from './SablierSerieJours.svelte'
  import { sablier } from './sablier.svelte'
  import { aucuneActivite, cartes, collection, vueTrophees, type NomSalon } from './stats'

  suivrePeriode(sablier)
  onMount(() => { void sablier.ouvrir() })

  const films = offre('badges')
  const nomSalon: NomSalon = (serveur, salon) => messagerie()?.nomDuSalon(serveur, salon) ?? null
  const pret = $derived(sablier.charge && !!sablier.stats && !!sablier.trophees && !!sablier.series)
  const vide = $derived(aucuneActivite(sablier.stats, sablier.trophees))
  const t = $derived(titre(sablier.periode, sablier.date))
  const echelle = $derived(Math.max(0, ...(sablier.activite ?? []).map((j) => j.seconds)))
  const liste = $derived(sablier.statsAJour ? cartes(sablier.statsAJour, nomSalon, sablier.aujourdhui, undefined, echelle) : [])
  const proches = $derived(sablier.trophees ? collection(sablier.trophees).proches : [])
  const aDebloquer = $derived(sablier.trophees ? vueTrophees(sablier.trophees, 'all', sablier.date).total : 0)
</script>

<div class="film-page sab" use:garderPlace>
  <div class="sab-page">
    {#if !pret}
      <Attente titre="Les stats ne s’affichent pas" erreur={sablier.erreur} reessayer={() => sablier.ouvrir()} texte="Lecture des stats…" />
    {:else if vide}
      <div class="sab-vide">
        <Icon name="sablier" size={44} />
        <h2 class="sab-h2">Rien à raconter pour l’instant</h2>
        <p>Tes stats se remplissent dès que tu regardes un titre, envoies un message ou passes en vocal. Elles restent privées tant que tu n’en décides pas autrement.</p>
        {#if films?.badges.ouvert()}
          <div class="sab-ligne" style:justify-content="center"><a class="plbls-button" href={films.service.adresse}>Ouvrir {films.service.nom}</a></div>
        {/if}
      </div>
      {#if aDebloquer > 0}
        <div class="sab-tro sab-tro--cache">
          <span class="sab-med sab-med--cache"><Icon name="trophee" size={26} /></span>
          <div class="sab-col"><p class="sab-h3">{pluriel(aDebloquer, 'trophée', 'trophées')} à débloquer</p><p class="sab-note">Le premier arrive dès ta première journée d’activité.</p></div>
        </div>
      {/if}
    {:else if sablier.stats && sablier.trophees && sablier.series}
      <section class="sab-sec" aria-label="Stats par domaine">
        <h2 class="sab-h2">{t.avant}<span class="sab-hl">{t.fort}</span></h2>
        <SablierPeriode />
        {#if sablier.erreur}
          <Attente erreur={sablier.erreur} reessayer={() => sablier.chargerStats()} />
        {:else if !sablier.statsAJour}
          <SablierAttente />
        {:else}
          <div class="sab-g sab-g2">
            {#each liste as c (c.domaine)}
              <SablierCarte carte={c} periode={sablier.periode} date={sablier.date} aujourdhui={sablier.aujourdhui} ailleurs={sablier.ailleurs[c.domaine] ?? null} onaller={(a) => sablier.aller(a.periode, a.date)} />
            {/each}
          </div>
        {/if}
      </section>
      <SablierSerieJours series={sablier.series} activite={sablier.activite} aujourdhui={sablier.aujourdhui} />
      {#if sablier.activite}<SablierActivite activite={sablier.activite} aujourdhui={sablier.aujourdhui} />{/if}
      <section class="sab-sec" aria-label="Presque là">
        <div class="sab-tete">
          <h2 class="sab-h2">{proches.length ? 'Presque là' : 'Trophées'}</h2>
          <a class="plbls-button plbls-button--contour" href={hrefStats('trophees')}>Voir tous mes trophées</a>
        </div>
        {#if proches.length}
          <ul class="sab-g sab-g-proches">
            {#each proches as p (p.id)}
              <li class="sab-tro" data-proche={p.key}>
                <SablierMedaille icone={p.icone} taille="g" matiere={p.matiere} anneau={{ pct: p.pct ?? 100, vers: p.vers }} />
                <div class="sab-col">
                  <p class="sab-surtitre sab-mat" data-matiere={p.vers}>{p.cible} · {p.pct} %</p>
                  <p class="sab-h3">{p.nom}</p>
                  <p class="sab-proche-num">{p.avancement}</p>
                  <p class="sab-note">{p.description}</p>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/if}
  </div>
</div>
{#if pret}<SablierAnnonce />{/if}
