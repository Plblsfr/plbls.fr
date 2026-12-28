export const ESPACES = {
  admin: () => import('../components/AdminSpace.svelte'),
  films: () => import('../sections/entracte/FilmsSpace.svelte'),
  regie: () => import('../sections/regie/RegieSpace.svelte'),
  sablier: () => import('../sections/sablier/SablierSpace.svelte'),
  tirelire: () => import('../sections/tirelire/TirelireSpace.svelte'),
  griffon: () => import('../sections/griffon/GriffonSpace.svelte'),
  pellicule: () => import('../sections/pellicule/PelliculeSpace.svelte'),
  atelier: () => import('../sections/atelier/AtelierSpace.svelte'),
  voyages: () => import('../sections/escale/VoyagesSpace.svelte'),
}
