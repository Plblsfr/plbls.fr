<script lang="ts">
  import { Modal, Icon, Bouton } from '@plbls/ui-svelte'
  import { notify } from '../../lib/ui'
  import { demanderDossier } from './gestes.svelte'
  import { griffon } from './griffon.svelte'

  let { genre, id, onclose }: { genre: 'note' | 'folder'; id: string; onclose: () => void } = $props()

  const element = $derived(genre === 'note' ? griffon.notes[id] : griffon.dossiers[id])
  const actuel = $derived(genre === 'note' ? (griffon.notes[id]?.folder_id ?? null) : (griffon.dossiers[id]?.parent_id ?? null))
  const nom = $derived(genre === 'note' ? (griffon.notes[id]?.title || 'Sans titre') : (griffon.dossiers[id]?.name ?? ''))

  const racinePartagee = $derived.by(() => {
    if (!element || element.role === 'owner') return null
    const c = griffon.chemin(actuel)
    return c[0]?.id ?? null
  })

  const exclus = $derived(genre === 'folder' ? griffon.descendants(id) : new Set<string>())

  type Ligne = { id: string | null; nom: string; niveau: number }
  const lignes = $derived.by<Ligne[]>(() => {
    const l: Ligne[] = []
    const parcourir = (parent: string | null, niveau: number) => {
      for (const d of Object.values(griffon.dossiers).filter((x) => !x.deleted_at && x.parent_id === parent).sort((a, b) => a.name.localeCompare(b.name, 'fr'))) {
        if (exclus.has(d.id) || d.role === 'read') continue
        l.push({ id: d.id, nom: d.name, niveau })
        parcourir(d.id, niveau + 1)
      }
    }
    if (racinePartagee) {
      const r = griffon.dossiers[racinePartagee]
      if (r && r.role !== 'read') l.push({ id: r.id, nom: r.name, niveau: 0 })
      parcourir(racinePartagee, 1)
    } else {
      l.push({ id: null, nom: 'Mes notes', niveau: 0 })
      for (const d of griffon.sousDossiers(null)) {
        if (exclus.has(d.id)) continue
        l.push({ id: d.id, nom: d.name, niveau: 1 })
        parcourir(d.id, 2)
      }
    }
    return l
  })

  function choisir(cible: string | null) {
    if (cible === actuel) { onclose(); return }
    if (genre === 'note') griffon.modifierNote(id, { folder_id: cible })
    else griffon.deplacerDossier(id, cible)
    notify.ok(`${genre === 'note' ? 'Rangée' : 'Rangé'} dans ${(cible && griffon.dossiers[cible]?.name) || 'Mes notes'}.`)
    onclose()
  }

  async function creer() {
    const d = await demanderDossier(racinePartagee)
    if (d) choisir(d)
  }
</script>

<Modal title="Déplacer « {nom} »" {onclose}>
  <ul class="grf-choix" aria-label="Destination">
    {#each lignes as l (l.id ?? 'racine')}
      <li>
        <button type="button" class="grf-choix-ligne" class:grf-ici={l.id === actuel} style:--niveau={l.niveau} disabled={l.id === actuel} onclick={() => choisir(l.id)}>
          <Icon name={l.id ? 'dossier' : 'maison'} size={16} /><span class="grow v-ell">{l.nom}</span>{#if l.id === actuel}<small>ici</small>{/if}
        </button>
      </li>
    {/each}
  </ul>
  {#if lignes.every((l) => l.id === null)}<p class="v-note">Tu n’as pas encore de dossier.</p>{/if}
  <div class="grf-actions"><Bouton variante="contour" icone="plus" onclick={() => void creer()}>Nouveau dossier</Bouton><Bouton variante="contour" onclick={onclose}>Annuler</Bouton></div>
</Modal>
