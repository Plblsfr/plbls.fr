<script lang="ts">
  import { EntetePage } from '@plbls/ui-svelte'
  import { complement, lireEntete, type PartieEntete } from '../lib/entete.svelte'
  import { ongletsService } from '../lib/ongletsservice'
  import { router } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'

  let props: PartieEntete = $props()

  const contexte = lireEntete()
  const partout = contexte?.chercher && { label: 'Rechercher partout', raccourci: 'Ctrl K', ouvrir: contexte.chercher }
  const partie = $derived({ ...props, ...complement.partie })
  const titre = $derived(partie.titre ?? ongletsService(router.page)?.liens.find((l) => l.actif)?.label ?? 'Plbls')
</script>

<EntetePage {...partie} {titre} onmenu={contexte?.menu} nonLus={app.totalNotifs} recherche={partie.recherche ?? partout} />
