<script lang="ts">
  import { Alerte, Attente, Bouton, confirmer, Etiquette, EtatVide, octets } from '@plbls/ui-svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { notify } from '$socle/lib/ui'
  import { requestAt } from '../lib/api'

  interface Copie { id: string; status: string; size: number | null; s3: boolean | null; started_at: string }
  interface Volume { id: string; name: string; path: string; state: 'none' | 'scheduled' | 'unknown' | 'database'; runs: Copie[] }
  interface Volumes { volumes: Volume[]; storages: { id: string; name: string }[]; copies: number }

  let { chemin }: { chemin: string } = $props()
  const uid = $props.id()
  const lecture = new Lecture(() => requestAt<Volumes>('', 'GET', `${chemin}/volumes`), 'Les volumes n’ont pas pu être lus.')
  let stockage = $state('')
  let occupe = $state('')
  const stockages = $derived(lecture.data?.storages ?? [])
  const choisi = $derived(stockages.find((s) => s.id === stockage) ?? stockages[0])
  const quand = (d: string) => new Date(d).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })
  void lecture.lire()

  function resume(v: Volume): string {
    if (v.state === 'database') return 'Base de données : sa sauvegarde se règle dans Coolify, page « Backups ».'
    if (v.state === 'unknown') return 'Ce Coolify ne dit pas si ce volume est sauvegardé : mets-le à jour.'
    if (v.state === 'none') return 'Pas sauvegardé.'
    const c = v.runs[0]
    if (!c) return 'Pas encore de copie.'
    if (c.status === 'running') return 'Copie en cours.'
    return `${c.status === 'success' ? 'Copié' : 'Échec'} le ${quand(c.started_at)}${c.size ? `, ${octets(c.size)}` : ''}${c.status === 'success' && !c.s3 ? ', sans le S3' : ''}`
  }
  const rate = (v: Volume) => !!v.runs[0] && v.runs[0].status !== 'running' && (v.runs[0].status !== 'success' || !v.runs[0].s3)

  async function agir(id: string, f: () => Promise<unknown>, fait: string) {
    occupe = id
    try { await f(); notify.ok(fait); await lecture.lire() } catch (e) { notify.error(e, 'L’action n’a pas abouti. Réessaie.') } finally { occupe = '' }
  }
  async function programmer(v: Volume) {
    if (!(await confirmer({ titre: `Sauvegarder ${v.name} ?`, message: `Coolify enverra une copie vers « ${choisi.name} » régulièrement et gardera les ${lecture.data!.copies} dernières. Pour l’arrêter, passe par Coolify.`, action: 'Sauvegarder' }))) return
    await agir(v.id, () => requestAt('', 'PUT', `${chemin}/volumes/${encodeURIComponent(v.id)}`, { storage: choisi.id }), 'Sauvegarde programmée.')
  }
  const copier = (v: Volume) => agir(v.id, () => requestAt('', 'POST', `${chemin}/volumes/${encodeURIComponent(v.id)}/copie`), 'Copie demandée.')
</script>

<section class="ad-col" aria-labelledby="{uid}-h">
  <h2 class="ad-h" id="{uid}-h">Sauvegarde des fichiers</h2>
  {#if !lecture.data}<Attente erreur={lecture.erreur} reessayer={lecture.lire} />
  {:else if !lecture.data.volumes.length}<EtatVide icone="boite">Ce service n’a pas de volume à sauvegarder.</EtatVide>
  {:else}
    {#if !stockages.length}<Alerte ton="attention">Aucun stockage S3 utilisable dans Coolify.</Alerte>
    {:else if stockages.length > 1}
      <div class="plbls-field"><label class="plbls-field__label" for="{uid}-s">Vers</label><select class="plbls-select" id="{uid}-s" bind:value={() => choisi.id, (v) => (stockage = v)}>{#each stockages as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select></div>
    {/if}
    <ul class="ad-carte">
      {#each lecture.data.volumes as v (v.id)}
        <li class="ad-l">
          <span class="t"><b>{v.name}</b><small>{v.path}</small><small>{resume(v)}</small></span>
          {#if v.state === 'scheduled'}
            <Etiquette ton={rate(v) ? 'danger' : 'ok'}>{rate(v) ? 'À regarder' : 'Programmée'}</Etiquette>
            <Bouton variante="contour" compact occupe={occupe === v.id} disabled={!!occupe} onclick={() => copier(v)}>Copier maintenant</Bouton>
          {:else if v.state === 'none' && choisi}<Bouton compact occupe={occupe === v.id} disabled={!!occupe} onclick={() => programmer(v)}>Sauvegarder</Bouton>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>
