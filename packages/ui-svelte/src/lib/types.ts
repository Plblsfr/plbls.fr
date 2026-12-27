import type { IconName } from '../composants/Icon.svelte'

export type OptionSegment<V> = { valeur: V; label: string; icone?: IconName; compte?: number | string; titre?: string; desactive?: boolean; href?: string }

export type SerieCourbe = { nom: string; valeurs: (number | null)[] }

export type Ton = 'info' | 'ok' | 'attention' | 'danger'
