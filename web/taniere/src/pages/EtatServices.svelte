<script lang="ts">
  import { Attente, Etiquette, EtatVide, Segments } from '@plbls/ui-svelte'
  import { completerEntete } from '$socle/lib/entete.svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import ListeFiche from '../components/ListeFiche.svelte'
  import LogoService from '../components/LogoService.svelte'
  import { requestAt } from '../lib/api'
  import { hrefs, router } from '../lib/route.svelte'
  import { etatDe } from '../lib/services'
  import FicheService from './FicheService.svelte'

  interface Service { uuid: string; kind: string; name: string; status: string }

  let { genre, uuid, vue }: { genre: string; uuid: string; vue: string } = $props()
  const services = new Lecture(() => requestAt<{ services: Service[] }>('', 'GET', '/api/deploiement/services'), 'Coolify ne répond pas pour le moment.')
  const recherche = $derived(router.parametre('q'))
  const etat = $derived(router.parametre('etat'))
  const probleme = (s: { vu: { ton: string } }) => s.vu.ton !== 'ok'
  const tous = $derived((services.data?.services ?? []).map((s) => ({ ...s, vu: etatDe(s.status) })).toSorted((a, b) => Number(probleme(b)) - Number(probleme(a)) || a.name.localeCompare(b.name)))
  const liste = $derived(tous.filter((s) => s.name.toLowerCase().includes(recherche.toLowerCase()) && (!etat || probleme(s))))
  const choisi = $derived(uuid ? { kind: genre, uuid } : liste[0])
  const garder = $derived({ q: recherche, etat })

  void services.lire()
  completerEntete(() => ({ recherche: { label: 'Rechercher un service', placeholder: 'Nom du service', valeur: recherche, onrecherche: (v: string) => router.regler({ q: v.trim() }) } }))
</script>

<div class="ad-page">
  <ListeFiche ouverte={!!uuid} retour={{ label: 'Services', href: hrefs.service(undefined, undefined, undefined, garder) }}>
    {#snippet gauche()}
      {#if !services.data}<Attente titre="Les services ne sont pas disponibles" texte="Lecture des services…" erreur={services.erreur} reessayer={services.lire} />
      {:else}
        <Segments label="Filtrer les services" valeur={etat} onchange={(v: string) => router.regler({ etat: v })} options={[{ valeur: '', label: 'Tous', compte: tous.length }, { valeur: 'probleme', label: 'À regarder', compte: tous.filter(probleme).length }]} />
        {#if liste.length}
          <nav class="ad-carte" aria-label="Liste des services">
            {#each liste as s (s.uuid)}
              <a class="ad-l b" class:sel={s.uuid === choisi?.uuid} aria-current={s.uuid === choisi?.uuid ? 'page' : undefined} href={hrefs.service(s.kind, s.uuid, vue, garder)}><LogoService nom={s.name} /><span class="t"><b>{s.name}</b></span>{#if probleme(s)}<Etiquette ton={s.vu.ton}>{s.vu.nom}</Etiquette>{:else}<span class="ad-pt"></span><span class="v-sr">{s.vu.nom}</span>{/if}</a>
            {/each}
          </nav>
        {:else}<EtatVide icone="boite">{recherche ? 'Aucun service ne correspond.' : etat ? 'Tous les services vont bien.' : 'Aucun service dans Coolify.'}</EtatVide>{/if}
      {/if}
    {/snippet}
    {#snippet droite()}{#if choisi}{#key choisi.uuid}<FicheService genre={choisi.kind} uuid={choisi.uuid} {vue} onchange={services.lire} />{/key}{/if}{/snippet}
  </ListeFiche>
</div>
