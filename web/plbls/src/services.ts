import '../../apps/estompe/messagerie'
import { router } from '../../socle/lib/route.svelte'
import { serviceEntracte } from '../../apps/entracte/service'
import { serviceEscale } from '../../apps/voyages/service'
import { servicePellicule } from '../../apps/pellicule/service'
import { serviceSablier } from '../../apps/stats/service'
import { serviceTirelire } from '../../apps/tirelire/service'
import { inscrire } from '../../socle/registre'
import DemandeAcces from './components/DemandeAcces.svelte'

if (serviceEntracte.autonome) serviceEntracte.autonome.DemandeAcces = DemandeAcces

inscrire(serviceEntracte)
inscrire(serviceSablier)
inscrire(serviceTirelire)
inscrire(servicePellicule)
inscrire(serviceEscale)
router.relire()
