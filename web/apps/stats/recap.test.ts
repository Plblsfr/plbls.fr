import { describe, expect, it } from 'vitest'
import { entracte, messagerie, recap, recaps, usage, virage, virageRempli } from './essais'
import { ecransDuRecap, figureDe, place, prochainRecap, rangerRecaps, titreRecap } from './recap'
import type { NomSalon } from './stats'

const nom: NomSalon = (_s, salon) => (salon === 'c1' ? 'général' : null)
const texte = (m: { texte: string }[]) => m.map((x) => x.texte).join('')

describe('découpage du récap en écrans', () => {
  it('rédige un écran par domaine à partir des totaux et des faits marquants', () => {
    const e = ecransDuRecap(recap(), nom)
    expect(e.map((x) => x.cle)).toEqual(['ouverture', 'usage', 'entracte', 'messaging', 'trophees'])
    expect(texte(e[0].grand)).toBe('Ton mois d’octobre')
    expect(e[0].texte).toBe('Cinq écrans. Flèche droite pour avancer, flèche gauche pour revenir.')
    expect(texte(e[1].grand)).toBe('31 h')
    expect(texte(e[1].titre)).toBe('de temps actif, sur 16 jours du mois.')
    expect(e[1].texte).toBe('Ta plus longue journée : samedi 17, avec 4 h 10. Surtout sur Windows.')
    expect(texte(e[2].grand)).toBe('23 épisodes')
    expect(texte(e[2].titre)).toBe('et 4 films. Tu as terminé 1 série.')
    expect(e[2].texte).toContain('Tu as enchaîné 5 épisodes d’un coup.')
    expect(texte(e[3].grand)).toBe('642 messages')
    expect(texte(e[3].titre)).toBe('dont 96 samedi 31, ta journée la plus bavarde.')
    expect(e[3].texte).toBe('# général reste ton salon. 9 h 20 en vocal, avec un appel de 2 h 35. Ton emoji du mois : 🎉')
    expect(texte(e[4].grand)).toBe('1 trophée')
    expect(texte(e[4].titre)).toBe('débloqué en octobre, et 41 jours d’affilée.')
    expect(e[4].trophees).toHaveLength(1)
  })

  it('raconte les trajets de Virage, sans la vitesse maximale', () => {
    const e = ecransDuRecap(recap({ virage: virageRempli() }), nom).find((x) => x.cle === 'virage')!
    expect(texte(e.grand)).toBe('842 km')
    expect(texte(e.titre)).toBe('en 14 trajets.')
    expect(e.texte).toBe('73 km/h de moyenne en roulant. Ton plus long trajet : 312 km. 1 h 30 dans les bouchons.')
    expect(ecransDuRecap(recap({ virage: virage() }), nom).map((x) => x.cle)).not.toContain('virage')
  })

  it('saute un écran sans rien à dire', () => {
    const pauvre = recap({ entracte: undefined, messaging: messagerie(), trophies: [], streak: { global: 1 }, highlights: [] })
    expect(ecransDuRecap(pauvre, nom).map((x) => x.cle)).toEqual(['ouverture', 'usage'])
    const vide = recap({ usage: usage(), entracte: (({ access: _a, ...s }) => s)(entracte()), messaging: messagerie(), trophies: [], streak: {}, highlights: [] })
    const e = ecransDuRecap(vide, nom)
    expect(e.map((x) => x.cle)).toEqual(['ouverture'])
    expect(e[0].texte).toBe('Peu de choses à raconter sur cette période.')
  })

  it('tait le nom d’un salon supprimé et garde le reste', () => {
    const e = ecransDuRecap(recap(), () => null)
    expect(e[3].texte).toBe('9 h 20 en vocal, avec un appel de 2 h 35. Ton emoji du mois : 🎉')
  })

  it('récap de l’année : titres et dates de l’année', () => {
    const e = ecransDuRecap(recap({ kind: 'year', period: '2026', from: '2026-01-01', to: '2026-12-31' }), nom)
    expect(texte(e[0].grand)).toBe('Ton année 2026')
    expect(texte(e[1].titre)).toBe('de temps actif, sur 16 jours de l’année.')
    expect(texte(e.find((x) => x.cle === 'messaging')!.titre)).toBe('dont 96 le 31 octobre, ta journée la plus bavarde.')
    expect(titreRecap(recap({ kind: 'year', period: '2026' }))).toBe('Récap · année 2026')
    expect(titreRecap(recap())).toBe('Récap · octobre 2026')
  })

  it('récap de l’année : plus d’écrans, un chiffre à écrire dans le ciel et des vœux à la fin', () => {
    const r = recap({ kind: 'year', period: '2026', from: '2026-01-01', to: '2026-12-31', streak: { global: 41, messaging: 30 } })
    r.usage = { ...r.usage, by_day: [{ day: '2026-02-01', seconds: 3600 }, { day: '2026-10-01', seconds: 7200 }] }
    const e = ecransDuRecap(r, nom)
    expect(e.map((x) => x.cle)).toEqual(['ouverture', 'usage', 'mois', 'entracte', 'heures', 'cinema', 'messaging', 'vocal', 'emoji', 'trophees', 'serie', 'voeux'].filter((c) => e.some((x) => x.cle === c)))
    const par = (cle: string) => e.find((x) => x.cle === cle)!
    expect(figureDe(e[0])).toEqual({ figure: '2026', unite: 'Ton année' })
    expect(figureDe(par('mois'))).toEqual({ figure: 'octobre', unite: '' })
    expect(par('mois').texte).toBe('Ton mois le plus calme : février, avec 1 h.')
    expect(figureDe(par('emoji')).figure).toBe('🎉')
    expect(figureDe(par('serie'))).toEqual({ figure: '41', unite: 'jours' })
    expect(texte(par('trophees').titre)).toBe('débloqué en 2026.')
    expect(figureDe(e[e.length - 1])).toEqual({ figure: '2027', unite: 'Bonne année 2027' })
  })

  it('sépare le chiffre de son unité', () => {
    const f = (t: string) => Object.values(figureDe({ cle: 'usage', grand: [{ texte: t }] }))
    expect(f('412 h')).toEqual(['412 h', ''])
    expect(f('45 min')).toEqual(['45', 'minutes'])
    expect(f('9\u00a0214 km')).toEqual(['9\u00a0214', 'kilomètres'])
    expect(f('9,2 km')).toEqual(['9,2', 'kilomètres'])
    expect(f('8\u00a0640 messages')).toEqual(['8\u00a0640', 'messages'])
  })

  it('situe parmi les autres sans jamais montrer un mauvais rang', () => {
    expect(place({ rank: 1, people: 14 })).toBe('Numéro 1 de l’année, devant 13 personnes')
    expect(place({ rank: 3, people: 14 })).toBe('3e sur 14 personnes')
    expect(place({ rank: 2, people: 60 })).toBe('Dans le top 4 %')
    expect(place({ rank: 10, people: 14 })).toBe('Devant 4 personnes')
    expect(place({ rank: 14, people: 14 })).toBe('')
    expect(place(undefined)).toBe('')
    const e = ecransDuRecap(recap({ kind: 'year', period: '2026', comparison: { messages: { rank: 2, people: 9 } } }), nom)
    expect(e.find((x) => x.cle === 'messaging')!.place).toBe('2e sur 9 personnes')
    expect(e.find((x) => x.cle === 'usage')!.place).toBe('')
  })

  it('limite les médailles et compte le reste', () => {
    const t = { name: 'T', description: '', icon: 'film', tier: 1, unlocked_at: '2026-10-02' }
    const e = ecransDuRecap(recap({ trophies: Array.from({ length: 9 }, () => t) }), nom).at(-1)!
    expect(e.trophees).toHaveLength(4)
    expect(e.reste).toBe(5)
  })
})

describe('liste des récaps', () => {
  it('met en avant le récap non vu, range les mois avec leurs trous, et les années', () => {
    const r = rangerRecaps(recaps())
    expect(r.nouveau?.id).toBe(12)
    expect(r.mois.map((c) => [c.label, c.recap?.id ?? null])).toEqual([['Septembre 2026', null], ['Août 2026', 9]])
    expect(r.annees.map((c) => c.label)).toEqual(['2025'])
    expect(rangerRecaps([])).toEqual({ nouveau: null, mois: [], annees: [] })
  })

  it('annonce le prochain récap', () => {
    expect(prochainRecap('2026-11-18')).toBe('1er décembre')
    expect(prochainRecap('2026-12-31')).toBe('1er janvier')
  })
})
