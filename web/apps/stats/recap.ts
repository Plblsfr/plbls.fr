import { deMois, distance, duree, dureeRonde, enMois, jourDeSemaine, jourEtMois, majuscule, MOIS, nombre, part, pluriel, versDate } from './formats'
import { libelleRecap } from './periodes'
import type { Fait, Rang, Recap, RecapResume, StatComparee, TropheePublic } from './sablier'
import type { CleLieu } from './lieux'
import { NOM_SECTION, salonTexte, salonVocal, type NomSalon } from './stats'

export interface Morceau { texte: string; fort?: boolean }
export interface Ecran {
  cle: CleLieu
  surtitre: string
  grand: Morceau[]
  titre: Morceau[]
  texte: string
  place: string
  trophees: TropheePublic[]
  reste: number
}

const MEDAILLES = 4
const JOUR_S = 86_400
const TOUR_DE_LA_TERRE_M = 40_075_000
const NOM_PLATEFORME: Record<string, string> = { web: 'le web', pwa: 'l’app web', windows: 'Windows', android: 'Android' }

const ecran = (cle: Ecran['cle'], surtitre: string, grand: Morceau[], titre: Morceau[], phrases: string[]): Ecran => ({ cle, surtitre, grand, titre, texte: phrases.filter(Boolean).join(' '), place: '', trophees: [], reste: 0 })
const fait = (r: Recap, genre: string): Fait | undefined => r.highlights.find((h) => h.kind === genre && h.value > 0)

const PERSONNES_POUR_UN_POURCENTAGE = 20
export function place(rang: Rang | undefined): string {
  if (!rang) return ''
  const { rank, people } = rang
  const derriere = people - rank
  if (derriere <= 0) return ''
  if (rank === 1) return `Numéro 1 de l’année, devant ${pluriel(derriere, 'personne', 'personnes')}`
  if (rank > people / 2) return `Devant ${pluriel(derriere, 'personne', 'personnes')}`
  return people >= PERSONNES_POUR_UN_POURCENTAGE ? `Dans le top ${Math.ceil((rank / people) * 100)} %` : `${rank}e sur ${nombre(people)} personnes`
}
function statComparee(r: Recap, cle: CleLieu): StatComparee | null {
  const e = r.entracte
  if (cle === 'entracte') return !e || e.episodes_watched + e.movies_watched <= 0 ? 'watched' : e.episodes_watched >= e.movies_watched ? 'episodes' : 'movies'
  if (cle === 'messaging') return r.messaging.total > 0 ? 'messages' : 'voice'
  const fixes: Partial<Record<CleLieu, StatComparee>> = { usage: 'usage', heures: 'watched', cinema: 'cinema', vocal: 'voice', emoji: 'reactions', virage: 'meters', route: 'driving' }
  return fixes[cle] ?? null
}
const quand = (r: Recap, jour: string) => (r.kind === 'year' ? `le ${jourEtMois(jour)}` : jourDeSemaine(jour))

function mois(r: Recap): Ecran | null {
  const parMois = new Map<number, number>()
  for (const j of r.usage.by_day) if (j.seconds > 0) parMois.set(versDate(j.day).getUTCMonth(), (parMois.get(versDate(j.day).getUTCMonth()) ?? 0) + j.seconds)
  if (parMois.size < 2) return null
  const tries = [...parMois.entries()].sort((a, b) => b[1] - a[1])
  const [calme, secondes] = tries[tries.length - 1]
  return ecran('mois', 'Ton mois le plus rempli', [{ texte: MOIS[tries[0][0]] }], [{ texte: 'avec ' }, { texte: dureeRonde(tries[0][1]), fort: true }, { texte: ' de temps actif.' }], [`Ton mois le plus calme : ${MOIS[calme]}, avec ${dureeRonde(secondes)}.`])
}

function usage(r: Recap): Ecran | null {
  const u = r.usage
  if (u.seconds < 60) return null
  const titre: Morceau[] = u.active_days >= 2
    ? [{ texte: 'de temps actif, sur ' }, { texte: pluriel(u.active_days, 'jour', 'jours'), fort: true }, { texte: r.kind === 'year' ? ' de l’année.' : ' du mois.' }]
    : [{ texte: 'de ' }, { texte: 'temps actif', fort: true }, { texte: '.' }]
  const longue = fait(r, 'longest_day')
  const plateforme = u.by_platform.length >= 2 && u.by_platform[0].seconds > 0 ? `Surtout sur ${NOM_PLATEFORME[u.by_platform[0].platform] ?? u.by_platform[0].platform}.` : ''
  const section = u.by_section.filter((s) => s.seconds > 0 && s.section !== 'autre').sort((a, b) => b.seconds - a.seconds)[0]
  return ecran('usage', 'Dans l’app', [{ texte: dureeRonde(u.seconds) }], titre, [
    longue?.day && u.active_days >= 2 ? `Ta plus longue journée : ${quand(r, longue.day)}, avec ${duree(longue.value)}.` : '',
    r.kind === 'year' && section ? `Ton coin préféré : ${NOM_SECTION[section.section] ?? section.section}, ${part(section.seconds, u.seconds)} % du temps.` : '',
    plateforme,
  ])
}

function entracte(r: Recap): Ecran | null {
  const e = r.entracte
  if (!e) return null
  const comptes = [
    { n: e.episodes_watched, texte: pluriel(e.episodes_watched, 'épisode', 'épisodes') },
    { n: e.movies_watched, texte: pluriel(e.movies_watched, 'film', 'films') },
  ].filter((c) => c.n > 0).sort((a, b) => b.n - a.n)
  if (!comptes.length && e.seconds < 60) return null
  const series: Morceau[] = e.series_completed > 0 ? [{ texte: 'Tu as terminé ' }, { texte: pluriel(e.series_completed, 'série', 'séries'), fort: true }, { texte: '.' }] : []
  let grand: string
  let titre: Morceau[]
  if (!comptes.length) {
    grand = dureeRonde(e.seconds)
    titre = [{ texte: 'passées devant ' }, { texte: 'Entracte', fort: true }, { texte: '.' }]
  } else {
    grand = comptes[0].texte
    if (comptes[1]) titre = [{ texte: `et ${comptes[1].texte}. ` }, ...series]
    else if (series.length) titre = series
    else titre = e.seconds >= 60 ? [{ texte: 'en ' }, { texte: dureeRonde(e.seconds), fort: true }, { texte: ' devant Entracte.' }] : [{ texte: 'vus ' }, { texte: r.kind === 'year' ? 'cette année' : 'ce mois-ci', fort: true }, { texte: '.' }]
  }
  const grosse = fait(r, 'biggest_day')
  const enchaines = fait(r, 'episodes_in_a_row')
  return ecran('entracte', 'Entracte', [{ texte: grand }], titre, [
    enchaines && enchaines.value >= 2 ? `Tu as enchaîné ${nombre(enchaines.value)} épisodes d’un coup.` : '',
    !heures(r) && grosse?.day && grosse.value < e.seconds ? `Ta plus grosse journée : ${duree(grosse.value)}, ${quand(r, grosse.day)}.` : '',
    r.kind === 'month' && e.cinema_sessions > 0 ? `${pluriel(e.cinema_sessions, 'séance', 'séances')} à plusieurs au salon cinéma.` : '',
  ])
}

function heures(r: Recap): Ecran | null {
  const e = r.entracte
  if (r.kind !== 'year' || !e || e.seconds < 3600 || e.episodes_watched + e.movies_watched <= 0) return null
  const grosse = fait(r, 'biggest_day')
  const jours = Math.floor(e.seconds / JOUR_S)
  return ecran('heures', 'Devant l’écran', [{ texte: dureeRonde(e.seconds) }], jours >= 2 ? [{ texte: 'devant Entracte, soit ' }, { texte: `${nombre(jours)} jours entiers`, fort: true }, { texte: '.' }] : [{ texte: 'devant ' }, { texte: 'Entracte', fort: true }, { texte: '.' }], [
    grosse?.day && grosse.value < e.seconds ? `Ta plus grosse journée : ${duree(grosse.value)}, ${quand(r, grosse.day)}.` : '',
    e.intros_skipped > 0 ? `${pluriel(e.intros_skipped, 'intro passée', 'intros passées')}.` : '',
  ])
}

function cinema(r: Recap): Ecran | null {
  const e = r.entracte
  if (!e || e.cinema_sessions <= 0) return null
  return ecran('cinema', 'Salon cinéma', [{ texte: pluriel(e.cinema_sessions, 'séance', 'séances') }], [{ texte: 'à plusieurs, ' }, { texte: 'au salon cinéma', fort: true }, { texte: '.' }], [
    e.cinema_seconds >= 60 ? `${duree(e.cinema_seconds)} de films et d’épisodes ensemble.` : '',
  ])
}

function vocal(r: Recap, nom: NomSalon): Ecran | null {
  const m = r.messaging
  if (m.total <= 0 || m.voice_seconds < 60) return null
  const prefere = fait(r, 'top_voice_channel')
  return ecran('vocal', 'En vocal', [{ texte: dureeRonde(m.voice_seconds) }], m.longest_call > 0 ? [{ texte: 'à parler, avec un appel de ' }, { texte: duree(m.longest_call), fort: true }, { texte: '.' }] : [{ texte: 'à parler ' }, { texte: 'en vocal', fort: true }, { texte: '.' }], [
    prefere?.server && prefere.channel && nom(prefere.server, prefere.channel) ? `Surtout dans le ${salonVocal({ server: prefere.server, channel: prefere.channel }, nom)}.` : '',
    m.screen_share_seconds >= 60 ? `${duree(m.screen_share_seconds)} de partage d’écran.` : '',
  ])
}

function emoji(r: Recap): Ecran | null {
  const e = fait(r, 'top_emoji')
  const m = r.messaging
  if (!e?.emoji) return null
  return ecran('emoji', 'Réactions', [{ texte: e.emoji }], [{ texte: 'Ton emoji de l’année, utilisé ' }, { texte: `${nombre(e.value)} fois`, fort: true }, { texte: '.' }], [
    m.reactions_given > 0 ? `${pluriel(m.reactions_given, 'réaction donnée', 'réactions données')}${m.reactions_received > 0 ? `, ${pluriel(m.reactions_received, 'reçue', 'reçues')}` : ''}.` : '',
  ])
}

function route(r: Recap): Ecran | null {
  const v = r.virage
  if (!v || v.trips <= 0 || v.driving_seconds < 3600) return null
  return ecran('route', 'Sur la route', [{ texte: dureeRonde(v.driving_seconds) }], v.night_seconds >= 60 ? [{ texte: 'à rouler, dont ' }, { texte: `${duree(v.night_seconds)} de nuit`, fort: true }, { texte: '.' }] : [{ texte: 'à ' }, { texte: 'rouler', fort: true }, { texte: '.' }], [
    v.traffic_seconds >= 60 ? `${duree(v.traffic_seconds)} dans les bouchons.` : '',
    v.longest_drive_seconds >= 60 ? `Ton plus long moment sans pause : ${duree(v.longest_drive_seconds)}.` : '',
  ])
}

function serie(r: Recap): Ecran | null {
  const jours = r.streak.global ?? 0
  if (jours < 2) return null
  const autres = [{ n: r.streak.messaging ?? 0, texte: 'en messagerie' }, { n: r.streak.entracte ?? 0, texte: 'devant Entracte' }].filter((s) => s.n >= 2)
  return ecran('serie', 'Jours d’affilée', [{ texte: pluriel(jours, 'jour', 'jours') }], [{ texte: 'd’affilée, ton ' }, { texte: 'meilleur enchaînement', fort: true }, { texte: ' de l’année.' }], [
    autres.length ? majuscule(`${autres.map((s) => `${s.texte} : ${nombre(s.n)}`).join(', ')}.`) : '',
  ])
}

const voeux = (r: Recap): Ecran => ecran('voeux', 'Merci pour cette année', [{ texte: 'Bonne année ' }, { texte: String(Number(r.period.slice(0, 4)) + 1), fort: true }], [], [])

function messagerie(r: Recap, nom: NomSalon): Ecran | null {
  const m = r.messaging
  if (m.total <= 0 && m.voice_seconds < 60) return null
  const vocal = m.voice_seconds >= 60
  const annee = r.kind === 'year'
  if (m.total <= 0) {
    const prefere = fait(r, 'top_voice_channel')
    return ecran('messaging', 'Messagerie et vocal', [{ texte: dureeRonde(m.voice_seconds) }], [{ texte: 'passées ' }, { texte: 'en vocal', fort: true }, { texte: '.' }], [
      prefere?.server && prefere.channel && nom(prefere.server, prefere.channel) ? `Surtout dans le ${salonVocal({ server: prefere.server, channel: prefere.channel }, nom)}.` : '',
      m.longest_call > 0 ? `Ton plus long appel : ${duree(m.longest_call)}.` : '',
    ])
  }
  const bavarde = fait(r, 'busiest_day')
  let titre: Morceau[]
  if (bavarde?.day && bavarde.value < m.total) titre = [{ texte: `dont ${nombre(bavarde.value)} ` }, { texte: quand(r, bavarde.day), fort: true }, { texte: ', ta journée la plus bavarde.' }]
  else if (vocal && !annee) titre = [{ texte: 'et ' }, { texte: `${dureeRonde(m.voice_seconds)} en vocal`, fort: true }, { texte: '.' }]
  else titre = [{ texte: m.total >= 2 ? 'envoyés ' : 'envoyé ' }, { texte: r.kind === 'year' ? 'cette année' : 'ce mois-ci', fort: true }, { texte: '.' }]
  const salon = fait(r, 'top_channel')
  const prefere = fait(r, 'top_emoji')
  const nomDuSalon = salon?.server && salon.channel && nom(salon.server, salon.channel) ? salonTexte({ server: salon.server, channel: salon.channel }, nom) : ''
  return ecran('messaging', 'Messagerie et vocal', [{ texte: pluriel(m.total, 'message', 'messages') }], titre, [
    nomDuSalon ? `${nomDuSalon} reste ton salon.` : '',
    annee && m.files > 0 ? `${pluriel(m.files, 'fichier envoyé', 'fichiers envoyés')}.` : '',
    vocal && !annee ? `${duree(m.voice_seconds)} en vocal${m.longest_call > 0 ? `, avec un appel de ${duree(m.longest_call)}` : ''}.` : '',
    prefere?.emoji && !annee ? `Ton emoji du mois : ${prefere.emoji}` : '',
  ])
}

function virage(r: Recap): Ecran | null {
  const v = r.virage
  if (!v || v.trips <= 0) return null
  const titre: Morceau[] = [{ texte: 'en ' }, { texte: pluriel(v.trips, 'trajet', 'trajets'), fort: true }, { texte: '.' }]
  return ecran('virage', 'Virage', [{ texte: distance(v.meters) }], titre, [
    v.average_speed_kmh ? `${nombre(v.average_speed_kmh)} km/h de moyenne en roulant.` : '',
    v.trips >= 2 && v.longest_trip_meters > 0 ? `Ton plus long trajet : ${distance(v.longest_trip_meters)}.` : '',
    r.kind === 'year' && part(v.meters, TOUR_DE_LA_TERRE_M) >= 1 ? `C’est ${part(v.meters, TOUR_DE_LA_TERRE_M)} % du tour de la Terre.` : '',
    v.traffic_seconds >= 60 && !(r.kind === 'year' && route(r)) ? `${duree(v.traffic_seconds)} dans les bouchons.` : '',
  ])
}

function trophees(r: Recap): Ecran | null {
  const serie = r.kind === 'year' ? 0 : (r.streak.global ?? 0)
  const quandDebloques = r.kind === 'year' ? `en ${r.period.slice(0, 4)}` : enMois(r.from)
  if (!r.trophies.length && serie < 2) return null
  let e: Ecran
  if (!r.trophies.length) e = ecran('trophees', 'Jours d’affilée', [{ texte: pluriel(serie, 'jour', 'jours') }], [{ texte: 'd’affilée, ton ' }, { texte: 'meilleur enchaînement', fort: true }, { texte: ' du mois.' }], [])
  else {
    const debloques = r.trophies.length >= 2 ? 'débloqués' : 'débloqué'
    const titre: Morceau[] = serie >= 2
      ? [{ texte: `${debloques} ${quandDebloques}, et ` }, { texte: pluriel(serie, 'jour', 'jours'), fort: true }, { texte: ' d’affilée.' }]
      : [{ texte: `${debloques} ` }, { texte: quandDebloques, fort: true }, { texte: '.' }]
    e = ecran('trophees', 'Trophées', [{ texte: pluriel(r.trophies.length, 'trophée', 'trophées') }], titre, [])
  }
  e.trophees = r.trophies.slice(0, MEDAILLES)
  e.reste = Math.max(0, r.trophies.length - MEDAILLES)
  return e
}

export function themeRecap(r: Pick<Recap, 'kind' | 'period'>): 'noel' | 'feu' | null {
  if (r.kind === 'year') return 'feu'
  return r.period.endsWith('-12') ? 'noel' : null
}

const UNITES: Record<string, string> = { min: 'minutes', km: 'kilomètres', m: 'mètres' }

export function figureDe(e: Pick<Ecran, 'cle' | 'grand'>): { figure: string; unite: string } {
  const entier = e.grand.map((m) => m.texte).join('')
  const fort = e.grand.find((m) => m.fort)
  if (fort) return { figure: fort.texte, unite: e.cle === 'voeux' ? entier : e.grand.filter((m) => !m.fort).map((m) => m.texte).join('').trim() }
  const m = /^([\d\u00a0,]+(?: h(?: \d+)?)?) (?!h)(.+)$/.exec(entier)
  return m ? { figure: m[1], unite: UNITES[m[2]] ?? m[2] } : { figure: entier, unite: '' }
}

export function titreRecap(r: Pick<Recap, 'kind' | 'period' | 'from'>): string {
  return r.kind === 'year' ? `Récap · année ${r.period.slice(0, 4)}` : `Récap · ${MOIS[versDate(r.from).getUTCMonth()]} ${r.period.slice(0, 4)}`
}

export function ecransDuRecap(r: Recap, nom: NomSalon, doigt = false): Ecran[] {
  const suite = (r.kind === 'year'
    ? [usage(r), mois(r), entracte(r), heures(r), cinema(r), messagerie(r, nom), vocal(r, nom), emoji(r), virage(r), route(r), trophees(r), serie(r)]
    : [usage(r), entracte(r), messagerie(r, nom), virage(r), trophees(r)]).filter((e): e is Ecran => e !== null)
  for (const e of suite) {
    const stat = statComparee(r, e.cle)
    if (stat) e.place = place(r.comparison?.[stat])
  }
  if (r.kind === 'year' && suite.length) suite.push(voeux(r))
  const total = suite.length + 1
  const de = deMois(r.from)
  const coupe = de.startsWith('d’') ? 2 : 3
  const grand: Morceau[] = r.kind === 'year'
    ? [{ texte: 'Ton année ' }, { texte: r.period.slice(0, 4), fort: true }]
    : [{ texte: `Ton mois ${de.slice(0, coupe)}` }, { texte: de.slice(coupe), fort: true }]
  const ouverture = ecran('ouverture', r.kind === 'year' ? 'Récap de l’année' : 'Récap du mois', grand, [], [
    total >= 2 ? `${resumeAnnonce(total)}. ${doigt ? 'Glisse, ou touche à droite pour avancer.' : 'Flèche droite pour avancer, flèche gauche pour revenir.'}` : 'Peu de choses à raconter sur cette période.',
  ])
  return [ouverture, ...suite]
}

export const NOMBRES = ['Zéro', 'Un', 'Deux', 'Trois', 'Quatre', 'Cinq', 'Six', 'Sept', 'Huit', 'Neuf', 'Dix']

export function resumeAnnonce(nb: number): string {
  const mot = NOMBRES[nb] ?? String(nb)
  return `${mot} ${nb >= 2 ? 'écrans' : 'écran'}`
}

export interface CaseRecap { periode: string; label: string; recap: RecapResume | null }
export interface Rangement { nouveau: RecapResume | null; mois: CaseRecap[]; annees: CaseRecap[] }

const moisPrecedent = (periode: string): string => {
  const [a, m] = periode.split('-').map(Number)
  return m <= 1 ? `${a - 1}-12` : `${a}-${String(m - 1).padStart(2, '0')}`
}

export function rangerRecaps(recaps: RecapResume[]): Rangement {
  const parPeriode = (genre: 'month' | 'year') => [...recaps].filter((r) => r.kind === genre).sort((a, b) => (a.period < b.period ? 1 : -1))
  const mois = parPeriode('month')
  const cases: CaseRecap[] = []
  if (mois.length) {
    const connus = new Map(mois.map((r) => [r.period, r]))
    const dernier = mois[mois.length - 1].period
    for (let p = mois[0].period, garde = 0; p >= dernier && garde < 600; p = moisPrecedent(p), garde++) cases.push({ periode: p, label: libelleRecap('month', p), recap: connus.get(p) ?? null })
  }
  const nouveau = recaps.toSorted((a, b) => (a.created_at < b.created_at ? 1 : -1)).find((r) => !r.seen) ?? null
  return {
    nouveau,
    mois: cases.filter((c) => !nouveau || c.recap?.id !== nouveau.id),
    annees: parPeriode('year').filter((r) => r.id !== nouveau?.id).map((r) => ({ periode: r.period, label: libelleRecap('year', r.period), recap: r })),
  }
}

export function prochainRecap(aujourdhui: string): string {
  const d = versDate(aujourdhui)
  return `1er ${MOIS[(d.getUTCMonth() + 1) % 12]}`
}
