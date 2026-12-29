import './messagerie'
import { router } from './lib/route.svelte'
import { serviceEntracte } from './sections/entracte/service'
import { serviceEscale } from './sections/escale/service'
import { servicePellicule } from './sections/pellicule/service'
import { serviceSablier } from './sections/sablier/service'
import { serviceTirelire } from './sections/tirelire/service'
import { inscrire } from './socle/registre'

inscrire(serviceEntracte)
inscrire(serviceSablier)
inscrire(serviceTirelire)
inscrire(servicePellicule)
inscrire(serviceEscale)
router.relire()
