<script lang="ts">
  import { Attente, Icon, Modal, Alerte, Bouton } from '@plbls/ui-svelte'
  import { entracteApi } from '../../lib/api'
  import { messageOf, notify } from '../../lib/ui'
  import ArrRaisons from './ArrRaisons.svelte'
  import { bytes, episodeCode, nomsLangues, serviceName, titleLabel, type ArrImportFile, type ArrQueueItem } from './arr'

  let { item, onclose, ondone }: { item: ArrQueueItem; onclose: () => void; ondone: () => void } = $props()

  let files = $state<ArrImportFile[] | null>(null)
  let chosen = $state<string[]>([])
  let error = $state('')
  let panne = $state('')
  let busy = $state(false)

  const service = $derived(serviceName(item.service))
  const importable = (f: ArrImportFile) => !!f.title && (item.service === 'radarr' || f.episodes.length > 0)

  async function lire() {
    try {
      const r = await entracteApi.arrImportable(item.service, item.id)
      files = r.items
      chosen = r.items.filter((f) => importable(f) && !f.rejections.length).map((f) => f.name)
    } catch (e) { panne = messageOf(e, `${service} ne retrouve pas les fichiers de ce téléchargement.`) }
  }
  $effect(() => { void lire() })

  const toggle = (nom: string) => { chosen = chosen.includes(nom) ? chosen.filter((n) => n !== nom) : [...chosen, nom] }

  async function send() {
    busy = true
    error = ''
    try {
      const r = await entracteApi.arrImport(item.service, item.id, chosen)
      notify.ok(`${r.files} fichier${r.files > 1 ? 's' : ''} envoyé${r.files > 1 ? 's' : ''} à l’import.`)
      ondone()
      onclose()
    } catch (e) {
      error = messageOf(e, 'L’import n’a pas pu être lancé.')
    } finally { busy = false }
  }
</script>

<Modal title="Importer « {titleLabel(item)} »" wide {onclose}>
  <form class="imp" onsubmit={(e) => { e.preventDefault(); void send() }}>
    {#if !files}
      <Attente erreur={panne} reessayer={lire} texte="Recherche des fichiers…" />
    {:else if !files.length}
      <p class="v-note">{service} ne trouve aucun fichier dans ce téléchargement.</p>
    {:else}
      <p class="v-note">Fichiers trouvés par {service} dans le téléchargement. Un fichier qu’il ne rattache à aucun titre ne peut pas être importé d’ici.</p>
      <ul class="adm-sous">
        {#each files as f (f.name)}
          <li>
            <label class="adm-coche grow"><input class="adm-case" type="checkbox" checked={chosen.includes(f.name)} disabled={!importable(f)} onchange={() => toggle(f.name)} />
              <span class="grow adm-body"><span class="adm-mono">{f.name}</span>
                <span class="v-note">{[f.title, f.episodes.map(episodeCode).filter(Boolean).join(', '), f.quality, nomsLangues(f.languages), bytes(f.size)].filter(Boolean).join(' · ') || 'non reconnu'}</span>
                {#if f.rejections.length}<span class="v-note adm-att"><Icon name="alerte" size={14} /> <ArrRaisons messages={f.rejections} service={item.service} /></span>{/if}
              </span>
            </label>
          </li>
        {/each}
      </ul>
    {/if}
    {#if error}<Alerte ton="danger">{error}</Alerte>{/if}
    <div class="v-actions">
      <Bouton variante="contour" onclick={onclose}>Annuler</Bouton>
      <Bouton type="submit" disabled={busy || !chosen.length}>Importer {chosen.length || ''}</Bouton>
    </div>
  </form>
</Modal>

<style>
  .imp { display: flex; flex-direction: column; gap: var(--espace-3); }
</style>
