<script lang="ts">
  import { messagerie } from '../../socle/messagerie'
  import { Alerte, Icon, Bouton } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefStats } from './adresses'
  import { notify } from '../../socle/lib/ui'
  import { NOM_ACTION } from './admin'
  import { messageDe } from './admin.svelte'
  import { confirmerMonEffacement } from './effacement'
  import { dateHeure } from './formats'
  import { enregistrer, sablierApi, type Vue } from './sablier'
  import { sablier } from './sablier.svelte'

  const VUES_COURTES = 10

  let export_ = $state<'' | 'cours' | 'echec'>('')
  let erreurExport = $state('')
  let effacement = $state(false)
  let vues = $state.raw<Vue[]>([])
  let erreurVues = $state(false)
  let toutes = $state(false)

  const chargerVues = () => sablierApi.vues().then((v) => { vues = v; erreurVues = false }, () => { erreurVues = true })
  onMount(() => { void chargerVues() })

  async function exporter() {
    if (export_ === 'cours') return
    export_ = 'cours'
    erreurExport = ''
    try {
      const f = await sablierApi.exporter()
      enregistrer(f.blob, f.nom)
      export_ = ''
    } catch (e) {
      erreurExport = messageDe(e)
      export_ = 'echec'
    }
  }

  async function effacer() {
    if (effacement || !(await confirmerMonEffacement())) return
    effacement = true
    try {
      await sablierApi.effacer()
      sablier.reinitialiser()
      void sablier.chargerNonVus()
      notify.ok('Tes stats sont effacées.')
      router.go(hrefStats())
    } catch (e) {
      notify.error(e, 'Tes stats n’ont pas pu être effacées')
    } finally {
      effacement = false
    }
  }

  const m = messagerie()
</script>

<section class="sab-sec" aria-label="Mes données">
  <h2 class="sab-h2">Mes données</h2>
  <div class="sab-g sab-g2">
    <div class="sab-card">
      <div class="sab-card-tete"><Icon name="telecharge" size={18} />Télécharger mes données</div>
      <p class="sab-note">Un fichier avec toutes tes stats, tes trophées et tes récaps.</p>
      {#if export_ === 'echec'}<p class="sab-note sab-erreur" role="alert">Le téléchargement a échoué. {erreurExport}</p>{/if}
      <div class="sab-ligne"><Bouton variante="contour" disabled={export_ === 'cours'} aria-busy={export_ === 'cours'} onclick={exporter}>{export_ === 'cours' ? 'Préparation du fichier…' : export_ === 'echec' ? 'Réessayer' : 'Télécharger'}</Bouton></div>
    </div>
    <div class="sab-card">
      <div class="sab-card-tete"><Icon name="corbeille" size={18} />Tout effacer</div>
      <p class="sab-note">Efface pour toujours tes stats, tes trophées, tes récaps et tes réglages de partage. Tes messages et ton historique Entracte ne bougent pas, et la liste de qui a consulté tes stats est gardée. Stats recommence à compter dès aujourd’hui.</p>
      <div class="sab-ligne"><Bouton danger disabled={effacement} onclick={effacer}>Effacer mes stats…</Bouton></div>
    </div>
  </div>
</section>

{#if vues.length || erreurVues}
  <section class="sab-sec" aria-label="Journal des consultations">
    <div class="sab-tete"><h2 class="sab-h2">Qui a consulté mes stats</h2><p class="sab-note">Chaque fois qu’un admin ouvre tes stats, c’est noté ici.</p></div>
    {#if erreurVues}
      <Alerte ton="danger">Impossible de lire qui a consulté tes stats.{#snippet action()}<Bouton variante="lien" compact onclick={() => void chargerVues()}>Réessayer</Bouton>{/snippet}</Alerte>
    {:else}
    <ul class="sab-card sab-card--serre">
      {#each toutes ? vues : vues.slice(0, VUES_COURTES) as v, n (n)}
        <li class="sab-reg sab-reg--fixe">{#if m}<m.Avatar pseudo={v.admin_name} size="sm" />{/if}<span class="sab-col sab-grow" style:gap="0"><b>{v.admin_name}</b><span class="sab-note">{NOM_ACTION[v.action]}</span></span><span class="sab-note">{dateHeure(v.date)}</span></li>
      {/each}
    </ul>
    {#if vues.length > VUES_COURTES && !toutes}<div class="sab-ligne"><Bouton variante="contour" onclick={() => (toutes = true)}>Voir les {vues.length}</Bouton></div>{/if}
    {/if}
  </section>
{/if}
