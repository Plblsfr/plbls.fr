<script lang="ts">
  import { Attente, Icon, Bouton } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { router, hrefs } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { notify } from '$plbls/lib/ui'
  import { nomPersonne } from './admin'
  import { admin } from './admin.svelte'
  import { confirmerEffacementDe } from '$plbls/sections/sablier/effacement'
  import { dateHeure, jourLocal, jourMoyen } from '$plbls/sections/sablier/formats'
  import { intitule, libelleRecap } from '$plbls/sections/sablier/periodes'
  import { sablierApi } from '$plbls/sections/sablier/sablier'
  import { lecturesDe } from './api'
  import SablierAttente from '$plbls/sections/sablier/SablierAttente.svelte'
  import SablierCarte from '$plbls/sections/sablier/SablierCarte.svelte'
  import SablierPeriode, { suivrePeriode } from '$plbls/sections/sablier/SablierPeriode.svelte'
  import SablierRecap from '$plbls/sections/sablier/SablierRecap.svelte'
  import SablierSeries from '$plbls/sections/sablier/SablierSeries.svelte'
  import SablierTrophees from '$plbls/sections/sablier/SablierTrophees.svelte'
  import { EtatSablier } from '$plbls/sections/sablier/sablier.svelte'
  import { cartes, SALON_INACCESSIBLE, type NomSalon } from '$plbls/sections/sablier/stats'

  let { sub }: { sub: string } = $props()
  // svelte-ignore state_referenced_locally
  const etat = new EtatSablier({ ...sablierApi, ...lecturesDe(sub) }, jourLocal, true)
  suivrePeriode(etat)
  let consultee = $state('')
  let recap = $state<number | null>(null)
  let effacement = $state(false)

  async function ouvrir() {
    await etat.ouvrir()
    if (etat.charge) { consultee = new Date().toISOString(); void etat.chargerRecaps() }
  }
  onMount(() => {
    if (!admin.personnes) void admin.charger()
    void ouvrir()
  })

  const nomSalon: NomSalon = () => null
  const personne = $derived(admin.trouver(sub))
  const nomCompte = $derived(personne ? nomPersonne(personne) : nomPersonne({ sub, name: null, known: true }))
  const nom = $derived(app.nomDuCompte(sub, nomCompte))
  const moi = $derived(sub === app.moi?.sub)
  const pret = $derived(etat.charge && !!etat.stats && !!etat.trophees && !!etat.series)
  const liste = $derived(etat.statsAJour ? cartes(etat.statsAJour, nomSalon, etat.aujourdhui, SALON_INACCESSIBLE) : [])

  async function effacer() {
    if (effacement || !(await confirmerEffacementDe(nom))) return
    effacement = true
    try {
      await admin.effacer(sub)
      notify.ok(`Les données de ${nom} sont effacées.`)
      router.remonter(hrefs.personne(sub))
    } catch (e) {
      notify.error(e, 'Les données n’ont pas pu être effacées')
    } finally {
      effacement = false
    }
  }

  completerEntete(() => ({ titre: nom, retour: { label: 'Sa fiche', href: hrefs.personne(sub) }, detail: etat.premierJour ? `Depuis le ${jourMoyen(etat.premierJour)}` : undefined }))
</script>

<section class="sab-sec" aria-label="Stats de {nom}">
  {#if !pret}
    <Attente titre="Les stats ne s’affichent pas" erreur={etat.erreur} reessayer={() => ouvrir()} texte="Lecture des stats…" />
  {:else if etat.stats && etat.trophees && etat.series}
    {#if moi}
      <div class="sab-alerte" role="note"><Icon name="oeil" size={18} /><p>Ce sont tes propres stats : cette consultation n’est pas notée au journal.</p></div>
    {:else if consultee}
      <div class="sab-alerte" role="status"><Icon name="oeil" size={18} /><p>Consultation notée au journal le {dateHeure(consultee)}. {nom} la voit dans « Partage et données ».</p></div>
    {/if}
    <SablierPeriode {etat} />
    {#if etat.erreur}
      <Attente erreur={etat.erreur} reessayer={() => etat.chargerStats()} />
    {/if}
    <p class="sab-note">{intitule(etat.periode, etat.date, etat.aujourdhui)} · mêmes stats que celles que {nom} voit</p>
    {#if !etat.erreur}
      {#if etat.statsAJour}
        <div class="sab-g sab-g2">
          {#each liste as c (c.domaine)}<SablierCarte carte={c} periode={etat.periode} date={etat.date} aujourdhui={etat.aujourdhui} />{/each}
        </div>
      {:else}
        <SablierAttente />
      {/if}
    {/if}
    <SablierSeries series={etat.series} />
    <SablierTrophees trophees={etat.trophees} periode={etat.periode} date={etat.date} aujourdhui={etat.aujourdhui} />
    {#if etat.recaps?.length}
      <section class="sab-sec" aria-label="Récaps">
        <h2 class="sab-h2">Récaps</h2>
        <ul class="sab-ligne">
          {#each etat.recaps as r (r.id)}<li><Bouton variante="contour" compact onclick={() => (recap = r.id)} aria-label="Regarder le récap {libelleRecap(r.kind, r.period)}">{libelleRecap(r.kind, r.period)}</Bouton></li>{/each}
        </ul>
      </section>
    {/if}
  {/if}
  <div class="sab-card">
    <div class="sab-tete" style:align-items="center">
      <div class="sab-col"><p class="sab-h3">Effacer les données de {nom}</p><p class="sab-note">Stats, trophées, récaps et réglages, définitivement. Stats recommence à compter ensuite. Un import d’historique rejoué après l’effacement serait compté de nouveau.</p></div>
      <Bouton danger disabled={effacement} onclick={effacer}>Effacer ses données…</Bouton>
    </div>
  </div>
</section>
{#if recap !== null}{#key recap}<SablierRecap id={recap} {nomSalon} {etat} onclose={() => (recap = null)} />{/key}{/if}
