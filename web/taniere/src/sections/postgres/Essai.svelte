<script lang="ts">
  import { Alerte, Attente, Bouton, confirmer, Etiquette, octets, pluriel } from '@plbls/ui-svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { notify } from '$socle/lib/ui'
  import { ApiError } from '../../lib/api'
  import { bilan, type Essai, ETAPES, pg, VERDICTS } from './postgres'

  let { serveur }: { serveur: string } = $props()
  const uid = $props.id()
  const lecture = new Lecture(() => pg.essai(serveur), 'Les copies n’ont pas pu être lues.')
  let source = $state('')
  let occupe = $state(false)
  const copies = $derived(lecture.data?.copies ?? [])
  const dernier = $derived(lecture.data?.last)
  const enCours = $derived(!!dernier && !dernier.finished_at)
  const choisie = $derived(copies.find((c) => c.source === source) ?? copies.find((c) => c.source === dernier?.source) ?? copies[0])
  const quand = (d: string) => new Date(d).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

  void lecture.lire()
  $effect(() => {
    if (!enCours) return
    const t = setInterval(() => void lecture.lire(), 3_000)
    return () => clearInterval(t)
  })

  async function essayer() {
    if (!(await confirmer({ titre: 'Essayer cette copie ?', message: `La copie du ${quand(choisie.made_at)} est restaurée dans une base temporaire, vérifiée, puis tout est supprimé. ${serveur} est seulement lu.`, action: 'Essayer' }))) return
    occupe = true
    try { await pg.essayer(serveur, choisie.source); await lecture.lire() } catch (e) { if (!(e instanceof ApiError && e.code === 'proof_required')) notify.error(e, 'L’essai n’a pas démarré. Réessaie.') } finally { occupe = false }
  }
</script>

{#snippet resultat(e: Essai)}
  {@const b = bilan(e)}
  <Alerte ton={b.ok ? 'ok' : 'danger'} titre={b.titre}>
    <span class="pg-erreur">{b.texte}</span>
  </Alerte>
  <p class="ad-doux">Copie du {quand(e.copy_made_at)}, essayée le {quand(e.started_at)}.</p>
  {#if !e.cleaned}<Alerte ton="attention">La base temporaire n’a pas pu être supprimée. Tanière réessaie au prochain essai ou à son redémarrage.</Alerte>{/if}
  {#if e.databases.length}
    <details><summary>Détail par base</summary>
      <ul class="ad-carte">
        {#each e.databases as d (d.name)}
          <li class="ad-l"><span class="t"><b>{d.name}</b>{#if d.tables !== null}<small>{pluriel(d.tables, 'table')}{d.live_tables !== null && d.live_tables !== d.tables ? ` (${d.live_tables} aujourd’hui)` : ''}, {pluriel(d.rows ?? 0, 'ligne')}</small>{/if}</span><Etiquette ton={d.state === 'ok' ? 'ok' : 'danger'}>{VERDICTS[d.state]}</Etiquette></li>
        {/each}
      </ul>
    </details>
  {/if}
{/snippet}

<section class="ad-col" aria-labelledby="{uid}-h">
  <h3 class="ad-h" id="{uid}-h">Essai de la sauvegarde</h3>
  {#if !lecture.data}<Attente erreur={lecture.erreur} reessayer={lecture.lire} />
  {:else if enCours && dernier}<Alerte ton="info" titre="Essai en cours">{ETAPES[dernier.step] ?? 'En cours.'} Tu peux quitter la page.</Alerte>
  {:else}
    {#if choisie}
      {#if copies.length > 1}
        <div class="plbls-field"><label class="plbls-field__label" for="{uid}-s">Copie à essayer</label><select class="plbls-select" id="{uid}-s" bind:value={() => choisie.source, (v) => (source = v)}>{#each copies as c (c.source)}<option value={c.source}>{c.source}</option>{/each}</select></div>
      {/if}
      <div class="ad-rang"><span class="ad-grow">Dernière copie complète : {quand(choisie.made_at)}, {octets(choisie.size)}</span><Bouton variante="contour" {occupe} onclick={essayer}>Essayer cette copie</Bouton></div>
    {:else}<Alerte ton="attention">Aucune copie complète trouvée sur le S3. Dans Coolify, « Database selection » doit être sur « All databases ».</Alerte>{/if}
    {#if dernier}{@render resultat(dernier)}{/if}
  {/if}
</section>
