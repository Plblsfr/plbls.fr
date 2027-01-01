<script lang="ts">
  import { Alerte, Attente, Bouton, EtatVide, Etiquette, pluriel } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { sentinelleApi, type Failles } from './api'
  import { quand } from './phrases'

  const APERCU = 8
  const lues = new Lecture<Failles>(() => sentinelleApi.failles(), 'Impossible de lire les failles pour le moment.')
  let toutes = $state(false)
  const vu = $derived(lues.data)
  const enRetard = $derived((vu?.elements ?? []).filter((e) => e.stale))
  const derniere = $derived((vu?.elements ?? []).map((e) => e.at).sort().at(-1))

  onMount(() => { void lues.lire() })
</script>

<section class="ad-col">
  <h2 class="ad-h">Failles connues</h2>
  {#if !vu}
    <Attente erreur={lues.erreur} reessayer={lues.lire} />
  {:else if !derniere}
    <EtatVide icone="bouclier">Aucune analyse reçue pour le moment.</EtatVide>
  {:else}
    {#if enRetard.length}<Alerte ton="attention">Pas d’analyse depuis plus de 3 jours : {enRetard.map((e) => e.name).join(', ')}.</Alerte>{/if}
    {#if vu.flaws.length}
      <ul class="ad-carte">
        {#each toutes ? vu.flaws : vu.flaws.slice(0, APERCU) as f (f.id + f.package + f.version + f.severity + f.fixed + f.title)}
          <li class="ad-l">
            <span class="t">
              <b>{f.package} {f.version}</b>
              <span>{f.title || f.id}</span>
              <small>
                {f.fixed ? `Correction : ${f.fixed}` : 'Pas encore de correction'} · {f.elements.join(', ')} · {#if f.id.startsWith('CVE-')}<a href="https://nvd.nist.gov/vuln/detail/{f.id}" target="_blank" rel="noreferrer">{f.id}</a>{:else if f.id.startsWith('GHSA-')}<a href="https://github.com/advisories/{f.id}" target="_blank" rel="noreferrer">{f.id}</a>{:else}{f.id}{/if}
              </small>
            </span>
            <Etiquette ton={f.severity === 'CRITICAL' ? 'danger' : 'attention'}>{f.severity === 'CRITICAL' ? 'Critique' : 'Grave'}</Etiquette>
          </li>
        {/each}
      </ul>
      {#if vu.flaws.length > APERCU && !toutes}<div><Bouton variante="contour" onclick={() => { toutes = true }}>Afficher les {vu.flaws.length} failles</Bouton></div>{/if}
    {:else}
      <EtatVide icone="bouclier">Aucune faille grave ou critique connue.</EtatVide>
    {/if}
    <p class="v-note">{pluriel(vu.elements.length, 'élément analysé', 'éléments analysés')}, dernière analyse le {quand(derniere)}.</p>
  {/if}
</section>
