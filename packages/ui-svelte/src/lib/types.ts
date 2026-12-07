import type { IconName } from '../composants/Icon.svelte'

export type OptionSegment<V> = { valeur: V; label: string; icone?: IconName; compte?: number | string; titre?: string; desactive?: boolean; href?: string }

export type Ton = 'info' | 'ok' | 'attention' | 'danger'
