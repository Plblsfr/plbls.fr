<script lang="ts">
  import { Attente, Etiquette, EtatVide, Icon, Segments } from '@plbls/ui-svelte'
  import { completerEntete } from '$socle/lib/entete.svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import LogoService from '../components/LogoService.svelte'
  import { requestAt } from '../lib/api'
  import { hrefs, router, type Lieu } from '../lib/route.svelte'
  import { etatDe } from '../lib/services'
  import FicheService from './FicheService.svelte'

  interface Service { uuid: string; kind: string; name: string; status: string }

  let { ici }: { ici: Lieu } = $props()
  const services = new Lecture(() => requestAt<{ services: Service[] }>('', 'GET', '/api/deploiement/services'), 'Coolify ne répond pas pour le moment.')
  const recherche = $derived(router.parametre('q'))
  const etat = $derived(router.parametre('etat'))
  const tous = $derived((services.data?.services ?? []).map((s) => ({ ...s, vu: etatDe(s.status) })))
  const probleme = (s: { vu: { ton: string } }) => s.vu.ton !== 'ok'
  const liste = $derived(tous.filter((s) => s.name.toLowerCase().includes(recherche.toLowerCase()) && (!etat || probleme(s))))

  $effect(() => { if (!ici.id) void services.lire() })
  completerEntete(() => (ici.id ? {} : { recherche: { label: 'Rechercher un service', placeholder: 'Nom du service', valeur: recherche, onrecherche: (v: string) => router.regler({ q: v.trim() }) } }))
</script>

{#if ici.id}
  {#key ici.id}<FicheService genre={ici.onglet} uuid={ici.id} />{/key}
{:else}
  <div class="ad-page">
    {#if !services.data}<Attente titre="Les services ne sont pas disponibles" texte="Lecture des services…" erreur={services.erreur} reessayer={services.lire} />
    {:else}
      <Segments label="Filtrer les services" valeur={etat} onchange={(v: string) => router.regler({ etat: v })} options={[{ valeur: '', label: 'Tous', compte: tous.length }, { valeur: 'probleme', label: 'À regarder', compte: tous.filter(probleme).length }]} />
      {#if liste.length}
        <ul class="ad-carte">
          {#each liste as s (s.uuid)}
            <li><a class="ad-l b" href={hrefs.service(s.kind, s.uuid)}><LogoService nom={s.name} /><span class="t"><b>{s.name}</b></span><Etiquette ton={s.vu.ton}>{s.vu.nom}</Etiquette><Icon name="droite" size={16} /></a></li>
          {/each}
        </ul>
      {:else}<EtatVide icone="boite">{recherche ? 'Aucun service ne correspond.' : etat ? 'Tous les services vont bien.' : 'Aucun service dans Coolify.'}</EtatVide>{/if}
    {/if}
  </div>
{/if}
