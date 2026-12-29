import './messagerie'
import { router } from './lib/route.svelte'
import { servicePellicule } from './sections/pellicule/service'
import { serviceTirelire } from './sections/tirelire/service'
import { inscrire } from './socle/registre'

inscrire(serviceTirelire)
inscrire(servicePellicule)
router.relire()
