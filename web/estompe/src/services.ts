import './messagerie'
import { router } from './lib/route.svelte'
import { servicePellicule } from './sections/pellicule/service'
import { inscrire } from './socle/registre'

inscrire(servicePellicule)
router.relire()
