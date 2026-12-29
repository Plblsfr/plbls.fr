export const ESPACES = {
  admin: () => import('../components/AdminSpace.svelte'),
  films: () => import('../sections/entracte/FilmsSpace.svelte'),
  sablier: () => import('../sections/sablier/SablierSpace.svelte'),
  atelier: () => import('../sections/atelier/AtelierSpace.svelte'),
  voyages: () => import('../sections/escale/VoyagesSpace.svelte'),
}
