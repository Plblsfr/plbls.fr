import './messagerie'
import { router } from './lib/route.svelte'
import { serviceEscale } from './sections/escale/service'
import { servicePellicule } from './sections/pellicule/service'
import { serviceTirelire } from './sections/tirelire/service'
import { inscrire } from './socle/registre'

inscrire(serviceTirelire)
inscrire(servicePellicule)
inscrire(serviceEscale)
router.relire()
