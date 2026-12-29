<script lang="ts">
  import { Attente, EtatVide } from '@plbls/ui-svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { Lecture } from '$plbls/lib/lecture.svelte'
  import JournalAcces from '../components/acces/JournalAcces.svelte'
  import { charger, type Catalogue } from '../lib/acces.svelte'
  import { api } from '../lib/api'
  import { router } from '../lib/route.svelte'
  import Journal from '../sections/sentinelle/Journal.svelte'

  let { onglet }: { onglet: string } = $props()
  const actions = new Lecture(() => api.adminLog())
  const erreurs = new Lecture(() => api.adminErrors())
  const catalogue = charger<Catalogue>(() => (onglet === 'administration' ? '/catalog' : null))
  $effect(() => { if (onglet === 'administration') void actions.lire(); else if (onglet === 'erreurs') void erreurs.lire() })
  const q = $derived(router.parametre('q'))
  const contient = (...champs: (string | number | null)[]) => champs.join(' ').toLocaleLowerCase('fr').includes(q.trim().toLocaleLowerCase('fr'))
  const faites = $derived((actions.data ?? []).filter((l) => contient(l.actor, l.action, l.target)))
  const ratees = $derived((erreurs.data ?? []).filter((e) => contient(e.status, e.method, e.path)))
  const quand = (d: string) => new Date(d).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })
  completerEntete(() => (onglet === 'services' ? {} : { recherche: { label: 'Rechercher dans le journal', placeholder: onglet === 'erreurs' ? 'Adresse ou code' : 'Personne, action ou cible', valeur: q, oninput: (v: string) => router.regler({ q: v }) } }))
</script>

<div class="ad-page">
  {#if onglet === 'services'}<Journal />
  {:else if onglet === 'administration'}
    <section class="ad-col" aria-labelledby="jo-actions">
      <h2 class="ad-h" id="jo-actions">Actions d'administration</h2>
      {#if !actions.data}<Attente erreur={actions.erreur} reessayer={actions.lire} />
      {:else if faites.length}<ul class="ad-carte">{#each faites as l}<li class="ad-l"><small class="ad-date">{quand(l.at)}</small><span class="t"><span><b>{l.actor}</b> {l.action}{l.target ? ` : ${l.target}` : ''}</span></span></li>{/each}</ul>
      {:else}<EtatVide icone="list">{q ? 'Aucune action ne correspond.' : 'Aucune action.'}</EtatVide>{/if}
    </section>
    {#if catalogue.data}<JournalAcces catalogue={catalogue.data} />{:else}<Attente erreur={catalogue.error} reessayer={catalogue.reload} />{/if}
  {:else}
    <p class="v-note">Les erreurs du serveur de Plbls, sur 30 jours.</p>
    {#if !erreurs.data}<Attente erreur={erreurs.erreur} reessayer={erreurs.lire} />
    {:else if ratees.length}<ul class="ad-carte">{#each ratees as e}<li class="ad-l"><small class="ad-date">{quand(e.at)}</small><span class="v-tag dgr">{e.status}</span><span class="t v-mono">{e.method} {e.path}</span></li>{/each}</ul>
    {:else}<EtatVide icone="ok">{q ? 'Aucune erreur ne correspond.' : 'Aucune erreur.'}</EtatVide>{/if}
  {/if}
</div>
