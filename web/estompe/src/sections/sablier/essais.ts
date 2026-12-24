import type { Catalogue, ClientSablier, Entracte, Journal, Personnes, TropheeAdmin, Messagerie, Partage, Profil, Recap, RecapResume, Series, Stats, Trophees, Usage, Virage } from './sablier'

export const AUJOURDHUI = '2026-11-18'
export const SERVEUR = 's1'

export const usage = (over: Partial<Usage> = {}): Usage => ({ period: 'month', from: '2026-11-01', to: '2026-11-30', seconds: 0, by_day: [], by_section: [], by_platform: [], longest_day: null, active_days: 0, first_day: '2026-09-03', ...over })
export const entracte = (over: Partial<Entracte> = {}): Entracte => ({ access: true, period: 'month', from: '2026-11-01', to: '2026-11-30', seconds: 0, movies_watched: 0, episodes_watched: 0, series_completed: 0, longest_session: 0, biggest_day: null, most_episodes_in_a_row: 0, abandoned: 0, intros_skipped: 0, cinema_seconds: 0, cinema_sessions: 0, ...over })
export const messagerie = (over: Partial<Messagerie> = {}): Messagerie => ({ period: 'month', from: '2026-11-01', to: '2026-11-30', total: 0, private: 0, by_channel: [], top_channel: null, busiest_day: null, reactions_given: 0, reactions_received: 0, top_emoji: null, files: 0, voice_seconds: 0, private_voice_seconds: 0, longest_call: 0, top_voice_channel: null, screen_share_seconds: 0, ...over })
export const virage = (over: Partial<Virage> = {}): Virage => ({ access: true, period: 'month', from: '2026-11-01', to: '2026-11-30', trips: 0, trips_without_destination: 0, meters: 0, driving_seconds: 0, stopped_seconds: 0, traffic_seconds: 0, night_seconds: 0, average_speed_kmh: null, top_speed_kmh: 0, detours: 0, saved_seconds: 0, reroutes: 0, fuel_cents: 0, toll_cents: 0, longest_trip_meters: 0, longest_drive_seconds: 0, biggest_day: null, ...over })
export const virageRempli = (): Virage => virage({ trips: 14, trips_without_destination: 5, meters: 842_300, driving_seconds: 41_400, stopped_seconds: 3900, traffic_seconds: 5400, night_seconds: 0, average_speed_kmh: 73, top_speed_kmh: 131, detours: 2, saved_seconds: 1260, reroutes: 3, fuel_cents: 6840, toll_cents: 2310, longest_trip_meters: 312_000, longest_drive_seconds: 7500, biggest_day: { day: '2026-11-08', meters: 402_000 } })

export const statsPleines = (): Stats => ({
  usage: usage({ seconds: 112_800, active_days: 16, longest_day: { day: '2026-11-08', seconds: 15_000 }, by_day: [{ day: '2026-11-01', seconds: 3600 }, { day: '2026-11-08', seconds: 15_000 }], by_section: [{ section: 'entracte', seconds: 60_000 }, { section: 'messagerie', seconds: 52_800 }], by_platform: [{ platform: 'windows', seconds: 100_000 }, { platform: 'android', seconds: 12_800 }] }),
  entracte: entracte({ seconds: 79_500, movies_watched: 4, episodes_watched: 23, series_completed: 1, longest_session: 13_200, biggest_day: { day: '2026-11-08', seconds: 18_900 }, most_episodes_in_a_row: 5, abandoned: 2, intros_skipped: 0, cinema_seconds: 23_400, cinema_sessions: 3 }),
  messaging: messagerie({ total: 642, private: 118, by_channel: [{ server: SERVEUR, channel: 'c1', messages: 281 }, { server: SERVEUR, channel: 'disparu', messages: 139 }], top_channel: { server: SERVEUR, channel: 'c1', messages: 281 }, busiest_day: { day: '2026-11-14', messages: 96 }, reactions_given: 87, reactions_received: 112, top_emoji: { emoji: '🎉', count: 41 }, files: 28, voice_seconds: 33_600, longest_call: 9300, top_voice_channel: { server: SERVEUR, channel: 'v1', seconds: 20_000 }, screen_share_seconds: 6600 }),
  virage: { access: false },
})
export const statsVides = (premier: string | null = '2026-09-03'): Stats => ({ usage: usage({ first_day: premier }), entracte: entracte(), messaging: messagerie(), virage: { access: false } })

export const trophees = (): Trophees => ({
  unlocked: [
    { id: 2, key: 'encore_un_episode', name: 'Encore un épisode', description: 'Des épisodes vus, un par un.', icon: 'tele', hidden: false, tier: 2, tiers: 4, unlocked_at: '2026-11-14', seen: false, shared: false, progress: { value: 284, next_threshold: 1000, unit: 'count' } },
    { id: 21, key: 'premier_jour', name: 'Premier jour', description: 'Ta première journée d’activité.', icon: 'etoile', hidden: false, tier: 1, tiers: 1, unlocked_at: '2026-09-03', seen: true, shared: false },
    { id: 28, key: 'signature', name: 'Signature', description: 'Le même emoji, encore et encore.', icon: 'sourire', hidden: true, tier: 1, tiers: 1, unlocked_at: '2026-10-02', seen: true, shared: false },
  ],
  in_progress: [
    { id: 1, key: 'cinephile', name: 'Cinéphile', description: 'Des films vus jusqu’au bout.', icon: 'film', tier: 1, tiers: 4, value: 38, next_threshold: 50, unit: 'count' },
    { id: 2, key: 'encore_un_episode', name: 'Encore un épisode', description: 'Des épisodes vus, un par un.', icon: 'tele', tier: 2, tiers: 4, value: 284, next_threshold: 1000, unit: 'count' },
  ],
  hidden_remaining: 4,
})
export const series = (): Series => ({ global: { current: 12, best: 41 }, entracte: { current: 0, best: 9 }, messaging: { current: 5, best: 41 } })
export const recaps = (): RecapResume[] => [
  { id: 12, kind: 'month', period: '2026-10', created_at: '2026-11-01T03:00:00Z', seen: false },
  { id: 9, kind: 'month', period: '2026-08', created_at: '2026-09-01T03:00:00Z', seen: true },
  { id: 5, kind: 'year', period: '2025', created_at: '2026-01-01T03:00:00Z', seen: true },
]
export const recap = (over: Partial<Recap> = {}): Recap => {
  const s = statsPleines()
  const { access: _e, ...e } = s.entracte as Entracte
  return {
    id: 12, kind: 'month', period: '2026-10', from: '2026-10-01', to: '2026-10-31', usage: s.usage, entracte: e, messaging: s.messaging,
    highlights: [{ kind: 'longest_day', value: 15_000, day: '2026-10-17' }, { kind: 'biggest_day', value: 18_900, day: '2026-10-04' }, { kind: 'episodes_in_a_row', value: 5 }, { kind: 'busiest_day', value: 96, day: '2026-10-31' }, { kind: 'top_channel', value: 281, server: SERVEUR, channel: 'c1' }, { kind: 'top_emoji', value: 41, emoji: '🎉' }],
    trophies: [{ name: 'Signature', description: 'Le même emoji.', icon: 'sourire', tier: 1, unlocked_at: '2026-10-02' }],
    streak: { global: 41, messaging: 41 },
    ...over,
  }
}
export const partage = (): Partage => ({
  stats: [{ key: 'usage.active_seconds', label: 'Temps actif', domain: 'usage', shared: false }, { key: 'messaging.messages', label: 'Messages envoyés', domain: 'messaging', shared: false }, { key: 'entracte.movies_watched', label: 'Films vus', domain: 'entracte', shared: false }],
  trophies: [{ id: 2, name: 'Encore un épisode', icon: 'tele', shared: false }],
})
export const profilVide = (): Profil => ({ month: [], total: [], trophies: [] })

export function fauxClient(over: Partial<ClientSablier> = {}): ClientSablier {
  return {
    me: async () => ({ sub: 'kc-moi', name: 'moi', email: '', permissions: { access: true, admin: false }, sections: ['stats'], heartbeat_seconds: 30 }),
    battre: async () => {},
    usage: async () => statsPleines().usage,
    entracte: async () => statsPleines().entracte,
    messagerie: async () => statsPleines().messaging,
    virage: async () => statsPleines().virage,
    trophees: async () => trophees(),
    series: async () => series(),
    nonVus: async () => ({ trophies: 0, recaps: 0 }),
    marquerVus: async () => {},
    recaps: async () => recaps(),
    recap: async () => recap(),
    partage: async () => partage(),
    partager: async () => partage(),
    profil: async () => profilVide(),
    vues: async () => [],
    exporter: async () => ({ blob: new Blob(['{}'], { type: 'application/json' }), nom: 'sablier-export-2026-11-18.json' }),
    effacer: async () => {},
    ...over,
  }
}

export const personnes = (): Personnes => ({
  directory: 'aegis',
  people: [
    { sub: 'kc-camille', name: 'Camille', known: true, last_seen: '2026-11-18T08:00:00Z', first_day: '2024-03-03', last_day: '2026-11-18', active_seconds_total: 1_483_200 },
    { sub: 'kc-moi', name: 'moi', known: true, last_seen: '2026-11-18T09:00:00Z', first_day: '2026-09-03', last_day: '2026-11-17', active_seconds_total: 187_200 },
    { sub: '7f3a9d2e-0000-4000-8000-0000000000c2', name: null, known: false, last_seen: null, first_day: '2024-03-03', last_day: '2026-06-12', active_seconds_total: 288_000 },
  ],
})
export const journal = (): Journal => ({
  directory: 'aegis',
  entries: [
    { id: 3, date: '2026-11-18T15:40:00Z', action: 'consultation', admin_sub: 'kc-sacha', admin_name: 'Sacha', target_sub: 'kc-camille', target_name: 'Camille' },
    { id: 2, date: '2026-10-30T08:31:00Z', action: 'effacement', admin_sub: 'kc-ines', admin_name: 'Inès', target_sub: '7f3a9d2e-0000-4000-8000-0000000000c2', target_name: null },
    { id: 1, date: '2026-09-03T08:02:00Z', action: 'consultation', admin_sub: 'kc-sacha', admin_name: 'Sacha', target_sub: 'kc-camille', target_name: 'Camille' },
  ],
  next_before: null,
})
export const catalogue = (): Catalogue => ({
  stats: [
    { key: 'usage.active_seconds', label: 'temps actif', domain: 'usage', unit: 'seconds', shareable: true, tiers: true },
    { key: 'usage.first_day', label: 'premier jour d’activité', domain: 'usage', unit: 'date', shareable: true, tiers: false },
    { key: 'messaging.messages', label: 'messages envoyés', domain: 'messaging', unit: 'count', shareable: true, tiers: true },
    { key: 'streak.global', label: 'série de jours', domain: 'usage', unit: 'days', shareable: true, tiers: true },
  ],
  exploits: [
    { key: 'long_appel', label: 'long appel', condition: 'secondes d’un appel', domain: 'messaging', unit: 'seconds', default_parameter: 10_800 },
    { key: 'mois_parfait', label: 'mois parfait', condition: 'du temps actif tous les jours d’un mois', domain: 'usage', unit: 'count', default_parameter: null },
  ],
  periods: ['day', 'week', 'month', 'all'],
})
export const tropheesAdmin = (): TropheeAdmin[] => [
  { id: 6, key: 'platine', name: 'Platine', description: 'Du temps passé dans l’app.', icon: 'casque', hidden: false, active: true, kind: 'tiers', stat: 'usage.active_seconds', period: 'all', thresholds: [86_400, 360_000, 1_800_000, 7_200_000], exploit: null, parameter: null, order: 6, unlocked_by: 4 },
  { id: 26, key: 'appel_fleuve', name: 'Appel fleuve', description: 'Un appel de trois heures.', icon: 'mic', hidden: true, active: false, kind: 'exploit', stat: null, period: null, thresholds: [], exploit: 'long_appel', parameter: 10_800, order: 26, unlocked_by: 0 },
  { id: 17, key: 'sur_la_lancee', name: 'Sur la lancée', description: 'Des jours d’affilée.', icon: 'etincelle', hidden: false, active: true, kind: 'tiers', stat: 'streak.global', period: 'all', thresholds: [3, 7], exploit: null, parameter: null, order: 17, unlocked_by: 11 },
]
