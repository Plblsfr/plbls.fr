import type { Phase } from '../../../apps/estompe/lib/store.svelte'

export const sessionOuverte = (phase: Phase): boolean => phase === 'ready' || phase === 'panne' || phase === 'sections' || phase === 'activate' || phase === 'denied'

export const lieuOuvert = (phase: Phase, route: string): string => (phase === 'ready' || phase === 'panne' || phase === 'sections' ? route : '')
