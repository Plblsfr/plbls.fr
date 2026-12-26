import { describe, expect, it } from 'vitest'
import { combinaison, touchesLisibles } from '../../../../web/estompe/src/lib/touches'
import {
  ajouterJeu, ajouterMessage, avecVoix, clipsALiberer, coinOverlay, dateClip, decisionEnvoi, detailsClip, DEFAUTS, dureeClip, dureeTampon, ecrireReglages, ETAT_INITIAL, etatOverlay, GO, jeuxDe, jeuxProposes, libelleMicro, lireReglages,
  messageClip, messageErreur, messageEtat, montagesTouches, nomComplet, nomDonne, nomExecutable, nomJeu, partUtilisee, phraseDossier, phraseEtat, plageClips, quand, raccourciPris, reglagesMoteur, sousTitreClip, taille, tailleOverlay,
  TAILLE_OVERLAY, titreNom, trierClips, trouverClips, type Clip, type Etat, type MessageOverlay,
} from './replay'

const MO = 1024 ** 2
const clip = (p: Partial<Clip>): Clip => ({ chemin: `C:\\Clips\\${p.nom ?? 'a'}.mp4`, nom: 'a', jeu: 'Jeu', date: '2026-11-12T10:00:00', dureeS: 30, tailleOctets: 40 * MO, vignette: null, codec: 'h264', largeur: 1920, hauteur: 1080, ips: 60, pistesAudio: 1, ...p })
const etat = (p: Partial<Etat>): Etat => ({ ...ETAT_INITIAL, ...p })

describe('réglages des clips', () => {
  it('part des défauts de l’issue, fonction désactivée', () => {
    expect(lireReglages(null)).toEqual(DEFAUTS)
    expect(DEFAUTS).toMatchObject({ actif: false, resolution: '1080p', ips: 60, dureeS: 30, qualite: 'haute', micro: false, curseur: false, raccourci: 'Alt+F10', dossier: null, quotaGo: 20, jeuxAjoutes: [], jeuxExclus: [] })
  })
  it('garde les réglages et l’activation d’un lancement à l’autre, même après une mise à jour', () => {
    const r = { ...DEFAUTS, actif: true, resolution: '1440p' as const, ips: 144, dureeS: 120, micro: true, jeuxExclus: ['a.exe'] }
    expect(lireReglages(ecrireReglages(r))).toEqual(r)
    expect(lireReglages(JSON.stringify({ ...r, version: '1.2.0' }))).toEqual(r)
  })
  it('retient l’ancien dossier, même quand c’était celui du départ', () => {
    for (const dossierPrecedent of [null, 'D:\\Clips']) expect(lireReglages(ecrireReglages({ ...DEFAUTS, dossierPrecedent })).dossierPrecedent).toBe(dossierPrecedent)
    expect(lireReglages(JSON.stringify({ dossierPrecedent: ' ' })).dossierPrecedent).toBeUndefined()
    expect('dossierPrecedent' in reglagesMoteur({ ...DEFAUTS, dossierPrecedent: null }, { libelle: null, reduction: 'off', gain: 1 })).toBe(false)
  })
  it('ramène une valeur illisible ou hors bornes à une valeur admise', () => {
    expect(lireReglages('{')).toEqual(DEFAUTS)
    expect(lireReglages('null')).toEqual(DEFAUTS)
    const r = lireReglages(JSON.stringify({ resolution: '8k', ips: 75, dureeS: 900, qualite: 'ultra', quotaGo: 0, raccourci: '', dossier: ' ', jeuxAjoutes: 'x', jeuxExclus: ['a.exe', 3, ' a.exe ', ''] }))
    expect(r).toEqual({ ...DEFAUTS, dureeS: 300, quotaGo: 1, jeuxExclus: ['a.exe'] })
    expect(lireReglages(JSON.stringify({ dureeS: 2 })).dureeS).toBe(15)
  })
  it('construit les réglages du moteur avec le micro des paramètres vocaux', () => {
    const r = { ...DEFAUTS, actif: true, micro: true, quotaGo: 5, jeuxAjoutes: ['C:\\Jeux\\a.exe'] }
    expect(reglagesMoteur(r, { libelle: 'Micro USB', reduction: 'standard', gain: 1.5 })).toEqual({
      actif: true, resolution: '1080p', ips: 60, dureeS: 30, qualite: 'haute', micro: true, microLibelle: 'Micro USB', microReduction: 'standard', microGain: 1.5,
      curseur: false, dossier: null, quotaOctets: 5 * GO, jeuxAjoutes: ['C:\\Jeux\\a.exe'], jeuxExclus: [],
    })
    expect(reglagesMoteur(r, { libelle: null, reduction: 'off', gain: 4 }).microGain).toBe(3)
    expect('raccourci' in reglagesMoteur(r, { libelle: null, reduction: 'off', gain: 1 })).toBe(false)
  })
  it('n’envoie pas les réglages vocaux tant que le micro n’est pas enregistré', () => {
    const a = reglagesMoteur(DEFAUTS, { libelle: 'Micro USB', reduction: 'off', gain: 2 })
    expect(a).toMatchObject({ micro: false, microLibelle: null, microReduction: 'strong', microGain: 1 })
    expect(a).toEqual(reglagesMoteur(DEFAUTS, { libelle: null, reduction: 'standard', gain: 0.5 }))
  })
  it('retrouve le libellé du micro choisi, ou rien pour le micro par défaut', () => {
    const l = [{ kind: 'audioinput' as const, deviceId: 'abc', label: ' Microphone (USB) (046d:0825) ' }, { kind: 'audiooutput' as const, deviceId: 'out', label: 'Casque' }, { kind: 'audioinput' as const, deviceId: 'vide', label: '' }]
    expect(libelleMicro(l, 'abc')).toBe('Microphone (USB) (046d:0825)')
    for (const id of ['', 'default', 'out', 'vide', 'inconnu']) expect(libelleMicro(l, id)).toBeNull()
  })
  it('tient les listes de jeux sans doublon et réduit un chemin au nom de l’exécutable', () => {
    expect(ajouterJeu(['C:\\a.exe'], ' c:\\A.exe ')).toEqual(['C:\\a.exe'])
    expect(ajouterJeu(['a.exe'], 'b.exe')).toEqual(['a.exe', 'b.exe'])
    expect(ajouterJeu(['a.exe'], '  ')).toEqual(['a.exe'])
    expect(nomExecutable('C:\\Jeux\\Mon Jeu\\jeu.exe')).toBe('jeu.exe')
    expect(nomExecutable('jeu.exe')).toBe('jeu.exe')
    expect([nomJeu('C:\\Jeux\\Mon Jeu.EXE'), nomJeu('Rocket League')]).toEqual(['Mon Jeu', 'Rocket League'])
  })
  it('propose les jeux ouverts puis ceux des clips, sans ceux déjà choisis', () => {
    const fenetres = [{ nom: 'Hades', chemin: 'C:\\Hades\\Hades.exe' }, { nom: 'Rocket League', chemin: 'D:\\RL\\RocketLeague.exe' }]
    const clips = [clip({ jeu: 'Rocket League' }), clip({ jeu: 'Fortnite' }), clip({ jeu: null })]
    expect(jeuxProposes(fenetres, clips, [], true)).toEqual([{ nom: 'Hades', valeur: 'C:\\Hades\\Hades.exe', ouvert: true }, { nom: 'Rocket League', valeur: 'D:\\RL\\RocketLeague.exe', ouvert: true }])
    expect(jeuxProposes(fenetres, clips, ['hades.exe'], false).map((j) => [j.nom, j.valeur])).toEqual([['Rocket League', 'RocketLeague.exe'], ['Fortnite', 'Fortnite']])
    expect(jeuxProposes([], clips, ['Fortnite'], false).map((j) => j.nom)).toEqual(['Rocket League'])
  })
})

describe('raccourci de sauvegarde', () => {
  it('le raccourci par défaut est celui que produit Alt+F10, et se lit en français', () => {
    expect(combinaison({ code: 'F10', ctrlKey: false, altKey: true, shiftKey: false, metaKey: false })).toBe(DEFAUTS.raccourci)
    expect(touchesLisibles(DEFAUTS.raccourci)).toBe('Alt + F10')
    expect(raccourciPris(DEFAUTS.raccourci)).toBe('Alt + F10 est déjà pris par un autre logiciel : aucun clip ne sera enregistré.')
  })
})

describe('formatage', () => {
  it('durée du tampon et durée d’un clip', () => {
    expect([15, 45, 60, 90, 300].map(dureeTampon)).toEqual(['15 s', '45 s', '1 min', '1 min 30', '5 min'])
    expect([0, 29.6, 65, 300].map(dureeClip)).toEqual(['0:00', '0:30', '1:05', '5:00'])
  })
  it('taille en Ko, Mo ou Go', () => {
    expect([0, 500, 300 * 1024, 850 * MO, 1.25 * GO, 20 * GO].map(taille)).toEqual(['0 o', '500 o', '300 Ko', '850 Mo', '1,3 Go', '20 Go'])
    expect(taille(2 * GO)).toBe('2 Go')
  })
  it('part du quota utilisée, plafonnée à 100', () => {
    expect(partUtilisee({ utiliseOctets: 5 * GO, quotaOctets: 20 * GO })).toBe(25)
    expect(partUtilisee({ utiliseOctets: 30 * GO, quotaOctets: 20 * GO })).toBe(100)
    expect(partUtilisee({ utiliseOctets: 1, quotaOctets: 0 })).toBe(0)
  })
  it('détails d’un clip : la définition seulement si elle change, et ta voix', () => {
    expect(detailsClip(clip({ hauteur: 1080, pistesAudio: 1 }), '1080p')).toBe('40 Mo')
    expect(detailsClip(clip({ hauteur: 2160, pistesAudio: 2 }), '1080p')).toBe('40 Mo · 2160p · avec ta voix')
    expect(detailsClip(clip({ hauteur: 1440 }), 'native')).toBe('40 Mo')
    expect(detailsClip(clip({ codec: null, hauteur: 0, ips: 0, pistesAudio: 0 }), '1080p')).toBe('40 Mo')
    expect([avecVoix(clip({ pistesAudio: 1, voix: true })), avecVoix(clip({ pistesAudio: 2, voix: false }))]).toEqual([true, false])
  })
  it('date d’un clip, vide si elle est illisible', () => {
    expect(dateClip('2026-11-12T10:05:00')).toContain('12 novembre 2026')
    expect(dateClip('')).toBe('')
  })
})

describe('nom d’un clip', () => {
  const maintenant = new Date(2026, 11, 25, 9, 0)
  it('dit le jour et l’heure à la place du nom de fichier', () => {
    expect(titreNom('Counter-Strike 2 2026-12-24 21-14-05', maintenant)).toBe('Hier, 21:14')
    expect(titreNom('Counter-Strike 2 2026-12-25 00-05-59.mp4', maintenant)).toBe('Aujourd’hui, 00:05')
    expect(titreNom('Counter-Strike 2 2026-11-02 08-30-00 (montage 2)', maintenant)).toBe('2 novembre, 08:30 (montage 2)')
    expect(titreNom('Hades 2025-12-24 21-14-05', maintenant)).toBe('24 décembre 2025, 21:14')
    expect(quand(new Date(2026, 11, 23, 23, 59), maintenant)).toBe('23 décembre, 23:59')
  })
  it('garde le nom donné par la personne, et met alors la date dessous', () => {
    const c = { nom: 'Doublé sur le pont', jeu: 'Counter-Strike 2', date: '2026-12-24T21:14:05' }
    expect([titreNom(c.nom), nomComplet(c), nomDonne(c.nom), sousTitreClip(c, maintenant)]).toEqual(['Doublé sur le pont', 'Doublé sur le pont', 'Doublé sur le pont', 'Counter-Strike 2 · Hier, 21:14'])
    const auto = { ...c, nom: 'Counter-Strike 2 2020-12-24 21-14-05', jeu: null }
    expect([nomDonne(auto.nom), sousTitreClip(auto), nomComplet(auto)]).toEqual(['', 'Counter-Strike 2', '24 décembre 2020, 21:14, Counter-Strike 2'])
  })
})

describe('état et dossier', () => {
  it('dit l’état en une phrase', () => {
    const r = { actif: true, dureeS: 60 }
    expect(phraseEtat(etat({ etat: 'arme', jeu: 'Hades' }), r)).toBe('Prêt : les 60 dernières secondes de ta partie sur Hades sont gardées.')
    expect(phraseEtat(etat({ etat: 'arme' }), { ...r, dureeS: 120 })).toBe('Prêt : les 2 dernières minutes de ta partie sont gardées.')
    expect(phraseEtat(ETAT_INITIAL, r)).toBe('En attente d’un jeu.')
    expect(phraseEtat(etat({ etat: 'arme' }), { ...r, actif: false })).toContain('Désactivé')
    expect(phraseEtat(etat({ etat: 'pause', raison: 'tu partages ton écran' }), r)).toBe('En pause : tu partages ton écran. Le début de ta partie est gardé.')
  })
  it('dit ce qui reste dans l’ancien dossier', () => {
    expect(phraseDossier(6, 0, null, 'D:\\Clips')).toBe('Tes 6 clips restent dans ton dossier Vidéos et ne seront plus affichés ici. Les nouveaux iront dans D:\\Clips.')
    expect(phraseDossier(1, 0, 'D:\\Clips', null)).toBe('Ton clip reste dans D:\\Clips et ne sera plus affiché ici. Les nouveaux iront dans ton dossier Vidéos.')
    expect(phraseDossier(2, 1, null, 'E:')).toContain('Tes 2 clips et ton montage restent')
  })
})

describe('galerie', () => {
  it('cherche par nom, jeu ou date écrite en lettres', () => {
    const l = [clip({ nom: 'Doublé sur le pont', jeu: 'Counter-Strike 2', date: '2026-12-03T10:00:00' }), clip({ nom: 'Hades 2026-11-02 21-14-05', jeu: 'Hades', date: '2026-11-02T21:14:05' })]
    expect(['pont', 'double', 'counter', '2 novembre', 'hades', 'rien', ''].map((q) => trouverClips(l, q).length)).toEqual([1, 1, 1, 1, 1, 0, 2])
  })
  it('choisit les plus anciens jusqu’à libérer un quart de la place', () => {
    const l = [clip({ nom: 'c', date: '2026-11-03T08:00:00', tailleOctets: 3 * GO }), clip({ nom: 'a', date: '2026-11-01T08:00:00', tailleOctets: 3 * GO }), clip({ nom: 'b', date: '2026-11-02T08:00:00', tailleOctets: 3 * GO })]
    expect(clipsALiberer(l, { utiliseOctets: 10 * GO, quotaOctets: 10 * GO }).map((c) => c.nom).sort()).toEqual(['a'])
    expect(clipsALiberer(l, { utiliseOctets: 11 * GO, quotaOctets: 10 * GO }).map((c) => c.nom)).toEqual(['a', 'b'])
    expect(clipsALiberer(l, { utiliseOctets: 7 * GO, quotaOctets: 10 * GO })).toEqual([])
  })
  it('nomme les montages touchés par une suppression, et rien sinon', () => {
    const projets = [{ nom: 'Soirée de mardi', clips: ['a.mp4', 'b.mp4'] }, { nom: 'Finale', clips: ['a.mp4'] }]
    expect(montagesTouches([clip({ nom: 'c' })], projets)).toBe('')
    expect(montagesTouches([clip({ nom: 'b' })], projets)).toBe(' Il sert dans ton montage « Soirée de mardi », qui perdra ce passage.')
    expect(montagesTouches([clip({ nom: 'a' }), clip({ nom: 'c' })], projets)).toBe(' Certains servent dans tes montages « Soirée de mardi » et « Finale », qui perdront ces passages.')
  })
  it('prend une suite de clips avec Maj, dans les deux sens', () => {
    expect(plageClips(['a', 'b', 'c', 'd'], 'c', 'a')).toEqual(['a', 'b', 'c'])
    expect(plageClips(['a', 'b'], 'parti', 'b')).toEqual(['b'])
  })

  const clips = [clip({ nom: 'vieux', date: '2026-11-10T08:00:00' }), clip({ nom: 'recent', date: '2026-11-12T09:00:00', jeu: 'Autre jeu' }), clip({ nom: 'depose', date: '2026-11-11T08:00:00Z', jeu: null }), clip({ nom: 'milieu', date: '2026-11-11T20:00:00' })]
  it('trie du plus récent au plus ancien, dates locales et UTC mêlées', () => {
    expect(trierClips(clips).map((c) => c.nom)).toEqual(['recent', 'milieu', 'depose', 'vieux'])
    expect(clips[0].nom).toBe('vieux')
  })
  it('filtre par jeu ; un fichier sans annexe va dans « Autres »', () => {
    expect(trierClips(clips, 'Jeu').map((c) => c.nom)).toEqual(['milieu', 'vieux'])
    expect(trierClips(clips, 'Autres').map((c) => c.nom)).toEqual(['depose'])
    expect(jeuxDe(clips)).toEqual([{ jeu: 'Autre jeu', nombre: 1 }, { jeu: 'Jeu', nombre: 2 }, { jeu: 'Autres', nombre: 1 }])
  })
})

describe('envoi dans un salon', () => {
  const limite = 100 * MO
  it('part tel quel en H.264 à une piste sous la limite', () => {
    expect(decisionEnvoi(clip({}), limite)).toBe('direct')
  })
  it('passe par la conversion pour le HEVC, deux pistes audio ou un codec inconnu', () => {
    expect(decisionEnvoi(clip({ codec: 'hevc' }), limite)).toBe('h264')
    expect(decisionEnvoi(clip({ pistesAudio: 2 }), limite)).toBe('h264')
    expect(decisionEnvoi(clip({ codec: null, dureeS: 0 }), limite)).toBe('h264')
  })
  it('propose le réencodage plus léger au-delà de la limite', () => {
    expect(decisionEnvoi(clip({ tailleOctets: 400 * MO, dureeS: 300 }), limite)).toBe('leger')
    expect(decisionEnvoi(clip({ tailleOctets: 400 * MO, dureeS: 0, codec: null }), limite)).toBe('leger')
  })
  it('refuse quand le débit qui tiendrait dans la limite est illisible', () => {
    expect(decisionEnvoi(clip({ tailleOctets: 400 * MO, dureeS: 300 }), 15 * MO)).toBe('refus')
    expect(decisionEnvoi(clip({ tailleOctets: 400 * MO, dureeS: 300 }), 18 * MO)).toBe('leger')
  })
})

describe('affichage en jeu des clips', () => {
  const m = (id: string): MessageOverlay => ({ id, genre: 'info', texte: id })
  it('annonce la pause, l’indisponibilité et la reprise avec leur raison', () => {
    const arme = etat({ etat: 'arme', jeu: 'Jeu' })
    expect(messageEtat(arme, etat({ etat: 'pause', raison: 'le partage d\'écran est prioritaire' }))).toEqual({ genre: 'info', texte: 'Clips en pause : le partage d\'écran est prioritaire' })
    expect(messageEtat(arme, etat({ etat: 'indisponible', raison: 'capture refusée' }))).toEqual({ genre: 'erreur', texte: 'Aucun clip possible pour l’instant : capture refusée' })
    expect(messageEtat(etat({ etat: 'pause' }), arme)).toEqual({ genre: 'info', texte: 'Clips : c’est reparti' })
    expect(messageEtat(etat({ etat: 'pause', raison: 'a' }), etat({ etat: 'pause', raison: 'b' }))?.texte).toBe('Clips en pause : b')
  })
  it('ne dit rien pour un armement, une fermeture du jeu ou un état répété', () => {
    expect(messageEtat(ETAT_INITIAL, etat({ etat: 'arme' }))).toBeNull()
    expect(messageEtat(etat({ etat: 'arme' }), ETAT_INITIAL)).toBeNull()
    expect(messageEtat(etat({ etat: 'pause', raison: 'a' }), etat({ etat: 'pause', raison: 'a' }))).toBeNull()
  })
  it('signale le repli sur le micro par défaut une seule fois', () => {
    const repli = etat({ etat: 'arme', microParDefaut: true })
    expect(messageEtat(ETAT_INITIAL, repli)?.texte).toContain('micro par défaut')
    expect(messageEtat(repli, repli)).toBeNull()
  })
  it('confirme le clip et reprend le message d’une erreur', () => {
    expect(messageClip({ dureeS: 30 })).toEqual({ genre: 'ok', texte: 'Clip enregistré (0:30)' })
    expect(messageErreur({ code: 'disque-plein', message: 'Disque plein.' })).toEqual({ genre: 'erreur', texte: 'Disque plein.' })
    expect(messageErreur({ code: 'gpu', message: '' }).texte).toContain('gpu')
  })
  it('garde les derniers messages seulement', () => {
    expect(ajouterMessage([m('a'), m('b'), m('c')], m('d')).map((x) => x.id)).toEqual(['b', 'c', 'd'])
  })
  it('n’ouvre la fenêtre que pour l’indicateur ou un message', () => {
    const r = { actif: true, micro: false }
    expect(etatOverlay(ETAT_INITIAL, r, [])).toBeNull()
    expect(etatOverlay(etat({ etat: 'arme' }), { actif: false, micro: true }, [])).toBeNull()
    expect(etatOverlay(etat({ etat: 'arme' }), r, [])).toEqual({ indicateur: true, micro: false, messages: [] })
    expect(etatOverlay(etat({ etat: 'arme' }), { actif: true, micro: true }, [])).toEqual({ indicateur: true, micro: true, messages: [] })
    expect(etatOverlay(etat({ etat: 'pause' }), { actif: true, micro: true }, [m('a')])).toEqual({ indicateur: false, micro: false, messages: [m('a')] })
  })
  it('dimensionne la fenêtre et évite le coin des participants', () => {
    const { l, indicateur, ligne, ecart } = TAILLE_OVERLAY
    expect(tailleOverlay({ indicateur: true, micro: false, messages: [] })).toEqual({ w: l, h: indicateur })
    expect(tailleOverlay({ indicateur: true, micro: false, messages: [m('a'), m('b')] })).toEqual({ w: l, h: indicateur + 2 * ligne + 2 * ecart })
    expect(tailleOverlay({ indicateur: false, micro: false, messages: [m('a')] })).toEqual({ w: l, h: ligne })
    expect(coinOverlay('ml')).toBe('tr')
    expect(coinOverlay('tr')).toBe('tl')
  })
})
