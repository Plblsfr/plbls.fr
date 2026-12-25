<script lang="ts">
  import { onMount } from 'svelte'
  import Partager from '../../components/Partager.svelte'
  import { contenuPartage } from '../../lib/partage'
  import { griffon } from './griffon.svelte'

  let { genre, id, onclose }: { genre: 'note' | 'folder'; id: string; onclose: () => void } = $props()

  const nom = $derived(genre === 'note' ? (griffon.notes[id]?.title || 'Sans titre') : (griffon.dossiers[id]?.name ?? ''))
  onMount(() => { void griffon.chargerPartages() })
</script>

<Partager
  {nom}
  explication={genre === 'folder' ? 'La personne verra le dossier, ses sous-dossiers et leurs notes.' : 'La personne verra seulement cette note.'}
  droits={[{ valeur: 'read', label: 'Peut lire' }, { valeur: 'write', label: 'Peut modifier' }]}
  partages={griffon.partages && griffon.donnes(genre, id)}
  erreur={griffon.erreurPartages}
  contenu={contenuPartage(genre === 'note' ? 'note' : 'dossier', id, nom)}
  partager={(qui, droit) => griffon.partager(genre, id, qui, droit)}
  retirer={(p) => griffon.retirerPartage(p)}
  relire={() => griffon.chargerPartages()}
  {onclose}
/>
