<script lang="ts">
  import { EntetePage } from '@plbls/ui-svelte'
  import { complement, lireEntete, type PartieEntete } from '../lib/entete.svelte'

  let props: PartieEntete = $props()

  const contexte = lireEntete()
  const partout = contexte?.chercher && { label: 'Rechercher partout', raccourci: 'Ctrl K', ouvrir: contexte.chercher }
  const partie = $derived({ ...props, ...complement.partie })
  const titre = $derived(partie.titre ?? contexte?.titre?.() ?? 'Plbls')
</script>

<EntetePage {...partie} {titre} onmenu={contexte?.menu} nonLus={contexte?.nonLus?.()} recherche={partie.recherche ?? partout} />
