<script lang="ts">
  import Partager, { type Cible, type Resultat } from '../../socle/components/Partager.svelte'
  import { contenuPartage } from '../../socle/lib/partage'
  import { ApiError } from '../../socle/http'
  import { message, pelliculeApi, type Album, type Partage } from './api'

  let { album, partages, onchange, onclose }: { album: Album; partages: Partage[]; onchange: (p: Partage[]) => void; onclose: () => void } = $props()

  async function partager(qui: Cible, droit: 'read' | 'add'): Promise<Resultat> {
    try {
      const p = await pelliculeApi.partager(album.id, qui, droit)
      onchange([...partages.filter((x) => x.id !== p.id), p])
      return { compte: p.account }
    } catch (e) {
      return { erreur: e instanceof ApiError && e.code === 'unknown_account' ? e.message : message(e, 'Le partage a échoué.') }
    }
  }

  async function retirer(id: string): Promise<string | null> {
    try { await pelliculeApi.retirerPartage(album.id, id); onchange(partages.filter((x) => x.id !== id)); return null } catch (e) { return message(e, 'Impossible de retirer ce partage.') }
  }
</script>

<Partager
  nom={album.name}
  explication="La personne retrouve l’album dans « Partagés avec moi »."
  droits={[{ valeur: 'read', label: 'Peut regarder' }, { valeur: 'add', label: 'Peut ajouter' }]}
  {partages}
  contenu={contenuPartage('album', album.id, album.name)}
  {partager}
  {retirer}
  {onclose}
/>
