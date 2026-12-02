import type { NomIconeQuai } from '@plbls/quai-ui'

export const TRACES_QUAI: Record<NomIconeQuai, string> = {
  actualise: '<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"/>',
  alerte: '<path d="M12 4 2.5 20h19zM12 10v4M12 17h.01"/>',
  bas: '<path d="M6 9l6 6 6-6"/>',
  boite: '<path d="M3 13l3-8h12l3 8v6H3zM3 13h5l1 2h6l1-2h5"/>',
  cadenas: '<path d="M6 11h12v10H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3"/>',
  chart: '<path d="M4 6h10M4 12h16M4 18h7"/>',
  cle: '<path d="M8 9a4 4 0 1 0 0 6 4 4 0 0 0 0-6zM11.5 12H21M18 12v3M21 12v2"/>',
  cloche: '<path d="M6 16v-5a6 6 0 0 1 12 0v5l2 2H4zM10 21h4"/>',
  copie: '<path d="M8 8h12v12H8zM4 16V4h12"/>',
  globe: '<path d="M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
  histoire: '<path d="M8 4h8v16H8zM4 7v10M20 7v10"/>',
  lecture: '<path d="M7 4.5v15a1 1 0 0 0 1.5.9l12-7.5a1 1 0 0 0 0-1.8l-12-7.5A1 1 0 0 0 7 4.5z"/>',
  oeil: '<path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z"/>',
  onde: '<path d="M4 10v4M8 7v10M12 4v16M16 8v8M20 11v2"/>',
  pause: '<rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  reglages: '<path d="M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM12 2v3M12 19v3M4.9 4.9 7 7M17 17l2.1 2.1M2 12h3M19 12h3M4.9 19.1 7 17M17 7l2.1-2.1"/>',
  telecharge: '<path d="M12 4v12M7 11l5 5 5-5M4 20h16"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
}

export const TRACES_CONSOLE = {
  ...TRACES_QUAI,
  menu: '<path d="M4 7h16M4 12h16M4 17h16"/>',
  sortie: '<path d="M15 4h4v16h-4M10 8l-4 4 4 4M6 12h11"/>',
  info: '<path d="M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v5M12 8h.01"/>',
} as const

export type NomIcone = keyof typeof TRACES_CONSOLE

export const PLEINES = new Set<string>(['lecture', 'pause'])
