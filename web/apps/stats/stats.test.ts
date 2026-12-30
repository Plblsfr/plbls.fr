import { describe, expect, it } from 'vitest'
import { AUJOURDHUI, entracte, messagerie, series, statsPleines, statsVides, trophees, usage, virage, virageRempli } from './essais'
import { aucuneActivite, barresParJour, carteEntracte, carteMessagerie, carteUsage, carteVirage, cartes, cartesSeries, collection, ecartSemaine, estVide, filtrerPieces, grilleActivite, matiereDe, quatreSemaines, SALON_SUPPRIME, vueTrophees, type NomSalon } from './stats'

const nom: NomSalon = (_s, salon) => ({ c1: 'général', v1: 'Canapé' })[salon] ?? null
const labels = (c: { lignes: { label: string }[] }) => c.lignes.map((l) => l.label)

describe('choix des stats à afficher', () => {
  it('C2 : une stat nulle sur la période n’a pas de ligne', () => {
    const s = statsPleines()
    const pleine = carteEntracte(s.entracte)
    expect(pleine.etat).toBe('pleine')
    expect(labels(pleine)).toEqual(['Plus longue session', 'Plus grosse journée', 'Épisodes enchaînés', 'Salon cinéma', 'Titres abandonnés avant la fin'])
    expect(labels(pleine)).not.toContain('Intros passées')
    const maigre = carteEntracte(entracte({ seconds: 3600, movies_watched: 1 }))
    expect(maigre.tuiles).toEqual([{ label: 'Film vu', valeur: '1' }])
    expect(maigre.lignes).toEqual([])
    expect(maigre.chiffre).toEqual({ valeur: '1 h', unite: 'regardées' })
  })

  it('Virage : vitesses, trajets sans destination et mesures non nulles seulement ; rien sans accès', () => {
    const c = carteVirage(virageRempli())
    expect(c.chiffre).toEqual({ valeur: '842 km', unite: 'parcourus' })
    expect(c.tuiles).toEqual([{ label: 'Trajets', valeur: '14' }, { label: 'Vitesse moyenne', valeur: '73 km/h' }, { label: 'Vitesse maximale', valeur: '131 km/h' }])
    expect(labels(c)).toEqual(['Temps à rouler', 'Temps à l’arrêt', 'Dans les bouchons', 'Sans destination', 'Plus long trajet', 'Plus long moment sans pause', 'Plus grosse journée', 'Détours acceptés', 'Recalculs', 'Carburant estimé', 'Péages estimés'])
    expect(c.lignes).toContainEqual({ label: 'Détours acceptés', valeur: '2 · 21 min de gagné' })
    expect(c.lignes).toContainEqual({ label: 'Péages estimés', valeur: '23 €' })
    expect(carteVirage(virage()).etat).toBe('vide')
    const domaines = (v: ReturnType<typeof virage> | { access: false }) => cartes({ ...statsPleines(), virage: v }, nom, AUJOURDHUI).map((x) => `${x.domaine}:${x.etat}`)
    expect(domaines({ access: false })).not.toContain('virage:sans-acces')
    expect(domaines(virageRempli())).toContain('virage:pleine')
    expect(estVide({ ...statsPleines(), virage: virage() }, 'virage')).toBe(true)
    expect(estVide(statsPleines(), 'virage')).toBe(false)
  })

  it('C2 : un domaine sans accès donne la carte courte, un domaine sans donnée une carte vide', () => {
    expect(carteEntracte({ access: false })).toMatchObject({ etat: 'sans-acces', tuiles: [], lignes: [] })
    expect(carteEntracte(entracte()).etat).toBe('vide')
    expect(carteMessagerie(messagerie(), nom).etat).toBe('vide')
    expect(carteUsage(usage(), AUJOURDHUI).etat).toBe('vide')
    const ordre = cartes({ ...statsPleines(), entracte: { access: false } }, nom, AUJOURDHUI).map((c) => `${c.domaine}:${c.etat}`)
    expect(ordre).toEqual(['usage:pleine', 'messaging:pleine', 'entracte:sans-acces'])
    expect(estVide(statsVides(), 'messaging')).toBe(true)
    expect(estVide(statsPleines(), 'messaging')).toBe(false)
  })

  it('résout le nom des salons au moment de l’affichage, « salon supprimé » sinon, compteurs conservés', () => {
    const c = carteMessagerie(statsPleines().messaging, nom)
    expect(c.parts.map((p) => [p.label, p.valeur])).toEqual([['# général', '281'], [SALON_SUPPRIME, '139'], ['Privés', '118']])
    expect(c.lignes.find((l) => l.label === 'En vocal')?.valeur).toBe('9 h 20 · salon « Canapé »')
    const inconnu = carteMessagerie(statsPleines().messaging, () => null)
    expect(inconnu.parts.map((p) => [p.label, p.valeur])).toEqual([['salons supprimés', '420'], ['Privés', '118']])
    expect(inconnu.lignes.find((l) => l.label === 'En vocal')?.valeur).toBe(`9 h 20 · ${SALON_SUPPRIME}`)
  })

  it('les conversations privées ne donnent qu’un total', () => {
    const c = carteMessagerie(messagerie({ total: 50, private: 50 }), nom)
    expect(c.chiffre?.valeur).toBe('50')
    expect(c.parts).toEqual([])
    expect(c.lignes).toEqual([])
  })

  it('regroupe les salons au-delà des trois premiers', () => {
    const salons = [5, 4, 3, 2, 1].map((n, i) => ({ server: 's1', channel: i === 0 ? 'c1' : `x${i}`, messages: n * 10 }))
    const c = carteMessagerie(messagerie({ total: 150, by_channel: salons }), nom)
    expect(c.parts.map((p) => [p.label, p.valeur])).toEqual([['salons supprimés', '100'], ['# général', '50']])
    const connus = carteMessagerie(messagerie({ total: 150, by_channel: salons.map((s) => ({ ...s, channel: 'c1' })) }), nom)
    expect(connus.parts.map((p) => [p.label, p.valeur])).toEqual([['# général', '50'], ['# général', '40'], ['# général', '30'], ['Autres salons', '30']])
  })

  it('carte d’utilisation : jours actifs sur jours écoulés, parts par section et plateforme seulement s’il y en a plusieurs', () => {
    const c = carteUsage(statsPleines().usage, AUJOURDHUI)
    expect(c.chiffre).toEqual({ valeur: '31 h 20', unite: 'de temps actif' })
    expect(c.lignes[0]).toEqual({ label: 'Jours actifs', valeur: '16 sur 18' })
    expect(c.parts.map((p) => p.label)).toEqual(['Entracte', 'Messagerie'])
    expect(c.etiquettes).toEqual(['Windows 89 %', 'Android 11 %'])
    expect(c.barres?.liste).toHaveLength(30)
    expect(c.barres?.liste.filter((b) => b.hauteur === 0)).toHaveLength(12)
    const seule = carteUsage(usage({ seconds: 600, active_days: 1, by_day: [{ day: '2026-11-18', seconds: 600 }], longest_day: { day: '2026-11-18', seconds: 600 }, by_section: [{ section: 'messagerie', seconds: 600 }], by_platform: [{ platform: 'web', seconds: 600 }] }), AUJOURDHUI)
    expect(seule.parts).toEqual([])
    expect(seule.etiquettes).toEqual([])
    expect(labels(seule)).toEqual(['Jours actifs'])
    expect(barresParJour(usage({ period: 'year', from: '2026-01-01', to: '2026-12-31', seconds: 10 }), AUJOURDHUI)).toEqual([])
    const tout = carteUsage(usage({ period: 'all', from: '2026-09-03', to: AUJOURDHUI, seconds: 7200, active_days: 3 }), AUJOURDHUI)
    expect(tout.lignes).toContainEqual({ label: 'Premier jour d’activité', valeur: '3 septembre 2026' })
  })

  it('séries : sans accès absentes, arrêtées en carte courte, jamais commencées absentes', () => {
    const liste = cartesSeries(series())
    expect(liste.map((s) => `${s.cle}:${s.etat}`)).toEqual(['global:en-cours', 'messaging:en-cours', 'entracte:arretee'])
    expect(liste[0]).toMatchObject({ nombre: '12', unite: 'jours', record: 'Record : 41 jours' })
    expect(cartesSeries({ global: { current: 0, best: 0 }, entracte: null, messaging: { current: 0, best: 0 } })).toEqual([])
  })

  it('trophées : récents de la période, en cours par avancement, cachés comptés', () => {
    const v = vueTrophees(trophees(), 'month', AUJOURDHUI)
    expect(v.recents.map((t) => t.key)).toEqual(['encore_un_episode'])
    expect(v.tous.map((t) => t.key)).toEqual(['encore_un_episode', 'premier_jour'])
    expect(v.cachesTrouves.map((t) => t.key)).toEqual(['signature'])
    expect(v.enCours.map((t) => t.key)).toEqual(['cinephile', 'encore_un_episode'])
    expect(v.cachesRestants).toBe(4)
    expect(v.debloques).toBe(3)
    expect(v.total).toBe(8)
    expect(vueTrophees(trophees(), 'month', '2026-08-15').recents).toEqual([])
  })

  it('matière d’une médaille : bronze, argent, or selon le palier, exploit sans palier ou caché', () => {
    expect(matiereDe({ tier: 0, tiers: 4 })).toBe('aucune')
    expect([1, 2, 3, 5].map((tier) => matiereDe({ tier, tiers: 5 }))).toEqual(['bronze', 'argent', 'or', 'or'])
    expect(matiereDe({ tier: 1, tiers: 1 })).toBe('exploit')
    expect(matiereDe({ tier: 2, tiers: 4, hidden: true })).toBe('exploit')
  })

  it('collection : un trophée par carte, les plus proches d’abord, puis les débloqués du plus récent au plus ancien', () => {
    const c = collection(trophees())
    expect(c.pieces.map((p) => p.key)).toEqual(['cinephile', 'encore_un_episode', 'premier_jour', 'signature'])
    expect(c.pieces[0]).toMatchObject({ matiere: 'bronze', vers: 'argent', cible: 'Vers l’argent', pct: 76, avancement: '38 / 50', palier: 'Palier 1 sur 4', palierVise: 2, debloque: null })
    expect(c.pieces[1]).toMatchObject({ matiere: 'argent', vers: 'or', pct: 28, debloque: '2026-11-14' })
    expect(c.pieces[2]).toMatchObject({ matiere: 'exploit', pct: null, cible: '', description: 'Ta première journée d’activité' })
    expect(c.pieces[3]).toMatchObject({ matiere: 'exploit', cache: true })
    expect(c.proches.map((p) => p.key)).toEqual(['cinephile', 'encore_un_episode'])
    expect(c.compte.map((x) => `${x.nom} ${x.n}`)).toEqual(['Bronze 1', 'Argent 1', 'Or 0', 'Exploits 2'])
    expect([c.debloques, c.total, c.cachesRestants]).toEqual([3, 8, 4])
    const haut = collection({ unlocked: [], in_progress: [{ id: 1, key: 'k', name: 'N', description: '', icon: 'film', tier: 3, tiers: 5, value: 1, next_threshold: 2, unit: 'count' }], hidden_remaining: 0 })
    expect(haut.pieces[0].cible).toBe('Vers le palier 4')
  })

  it('grille d’activité : 53 semaines du lundi au dimanche jusqu’à la semaine en cours, quatre niveaux selon le temps actif', () => {
    const g = grilleActivite([{ day: '2025-11-16', seconds: 999 }, { day: '2025-11-17', seconds: 100 }, { day: '2026-11-17', seconds: 4000 }, { day: '2026-11-18', seconds: 1000 }, { day: '2026-11-19', seconds: 50 }], AUJOURDHUI)
    expect(g.cases).toHaveLength(371)
    expect(g.du).toBe('2025-11-17')
    expect(g.cases[0]).toMatchObject({ jour: '2025-11-17', niveau: 1, futur: false })
    expect(g.cases.at(-1)).toMatchObject({ jour: '2026-11-22', futur: true, niveau: 0 })
    const jour = (j: string) => g.cases.find((c) => c.jour === j)!
    expect(jour('2026-11-17')).toMatchObject({ niveau: 4, titre: 'mardi 17 novembre, 1 h 06' })
    expect(jour(AUJOURDHUI)).toMatchObject({ niveau: 1, aujourdhui: true })
    expect(jour('2026-11-19')).toMatchObject({ niveau: 0, futur: true })
    expect(jour('2026-11-10').titre).toBe('mardi 10 novembre, pas d’activité')
    expect(g.actifs).toBe(3)
    expect(g.mois).toHaveLength(53)
    expect(g.mois.filter(Boolean)).toEqual(['déc.', 'janv.', 'févr.', 'mars', 'avr.', 'mai', 'juin', 'juil.', 'août', 'sept.', 'oct.', 'nov.'])
  })

  it('quatre dernières semaines : la série part d’aujourd’hui, ou d’hier si la journée n’a pas encore compté', () => {
    const jours = ['2026-11-10', '2026-11-15', '2026-11-16', '2026-11-17'].map((day) => ({ day, seconds: 60 }))
    const q = quatreSemaines(jours, AUJOURDHUI, 3)
    expect(q).toHaveLength(28)
    expect([q[0].jour, q.at(-1)?.jour]).toEqual(['2026-10-26', '2026-11-22'])
    const etats = (liste: typeof q) => Object.fromEntries(liste.filter((j) => j.jour >= '2026-11-10' && j.jour <= '2026-11-19').map((j) => [j.jour.slice(8), j.etat]))
    expect(etats(q)).toEqual({ '10': 'actif', '11': 'vide', '12': 'vide', '13': 'vide', '14': 'vide', '15': 'serie', '16': 'serie', '17': 'serie', '18': 'vide', '19': 'futur' })
    expect(q.find((j) => j.aujourdhui)?.numero).toBe(18)
    expect(etats(quatreSemaines(jours, AUJOURDHUI, 2))['15']).toBe('actif')
    expect(etats(quatreSemaines([...jours, { day: AUJOURDHUI, seconds: 60 }], AUJOURDHUI, 4))['18']).toBe('serie')
  })

  it('la semaine a ses sept barres dès lundi, avec leur jour, et la même échelle que celle qu’on lui donne', () => {
    const b = barresParJour(usage({ period: 'week', from: '2026-11-16', to: '2026-11-22', by_day: [{ day: '2026-11-16', seconds: 3600 }] }), '2026-11-16', 7200)
    expect(b.map((x) => x.repere).join('')).toBe('LMMJVSD')
    expect(b[0]).toMatchObject({ hauteur: 50, texte: 'lundi 16 novembre, 1 h' })
    expect(b[1]).toMatchObject({ hauteur: 0, texte: 'mardi 17 novembre, pas encore là' })
  })

  it('écart avec la semaine d’avant : à pareil jour tant que la semaine n’est pas finie, rien sans semaine d’avant', () => {
    const avant = usage({ period: 'week', from: '2026-11-09', to: '2026-11-15', seconds: 9000, by_day: [{ day: '2026-11-09', seconds: 3600 }, { day: '2026-11-11', seconds: 3600 }, { day: '2026-11-14', seconds: 1800 }] })
    const cette = usage({ period: 'week', from: '2026-11-16', to: '2026-11-22', seconds: 4800 })
    expect(ecartSemaine(cette, avant, AUJOURDHUI)).toBe('40 min de moins que la semaine dernière à pareil jour')
    expect(ecartSemaine({ ...cette, seconds: 7230 }, avant, AUJOURDHUI)).toBe('Autant que la semaine dernière à pareil jour')
    expect(ecartSemaine({ ...cette, seconds: 14_640 }, avant, '2026-12-02')).toBe('1 h 34 de plus que la semaine d’avant')
    expect(ecartSemaine({ ...cette, first_day: '2026-11-16' }, avant, AUJOURDHUI)).toBeUndefined()
    expect(ecartSemaine(cette, undefined, AUJOURDHUI)).toBeUndefined()
  })

  it('trophées filtrés : débloqués terminés d’abord puis du plus récent au plus ancien, en cours du plus proche, cherchés par leur nom', () => {
    const { pieces } = collection(trophees())
    const cles = (voir: 'debloques' | 'cours' | 'tous', mot = '') => filtrerPieces(pieces, voir, mot, (s) => s.toLowerCase()).map((p) => p.key)
    expect(cles('debloques')).toEqual(['signature', 'premier_jour', 'encore_un_episode'])
    expect(cles('cours')).toEqual(['cinephile', 'encore_un_episode'])
    expect(cles('tous', 'ciné')).toEqual(['cinephile'])
  })

  it('reconnaît une personne sans aucune activité', () => {
    expect(aucuneActivite(statsVides(null), { unlocked: [], in_progress: [], hidden_remaining: 2 })).toBe(true)
    expect(aucuneActivite(statsVides(), { unlocked: [], in_progress: [], hidden_remaining: 2 })).toBe(false)
    expect(aucuneActivite(null, null)).toBe(false)
  })
})
