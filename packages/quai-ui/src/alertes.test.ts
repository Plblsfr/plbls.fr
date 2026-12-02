import { describe, expect, it } from 'vitest'
import { ErreurQuai } from './client'
import {
  alertesEnCours, attentes, bandeauMiseAJour, canauxDeRegle, changerGenre, conditionRegle, corpsCanal, corpsRegle, corpsSilence, delaiLisible, etatAlerte, etatCanal, etatMiseAJour, formCanal, formRegle,
  formSilence, genresProposes, historique, lienSujet, nomSujet, peutAccuser, porteeSilence, raisonEchec, resteAvant, resumeAlertes, secretPose, silenceDeAlerte, silencesActifs, validerCanal, validerRegle,
  validerSilence, valeurAlerte, type Alerte, type Canal, type MiseAJour, type Regle, type Silence,
} from './alertes'

const nb = (s: string) => s.replace(/[  ]/g, ' ')
const alerte = (a: Partial<Alerte>): Alerte => ({ id: 1, rule_id: 1, rule_name: 'Service tombé', kind: 'service_down', severity: 'critical', subject: 'service:web', service: 'web', message: 'arrêté', value: null, threshold: null, status: 'firing', started_at: '2026-12-02T10:00:00Z', resolved_at: null, last_seen_at: '2026-12-02T10:00:00Z', occurrences: 1, silenced: false, acknowledged_at: null, acknowledged_by: null, ...a })
const regle = (r: Partial<Regle>): Regle => ({ id: 1, name: 'Disque', kind: 'disk', enabled: true, severity: 'critical', threshold: 90, for_s: 300, service: null, notify_resolved: true, channels: [], created_at: '', updated_at: '', ...r })
const canal = (c: Partial<Canal>): Canal => ({ id: 1, name: 'ops', kind: 'webhook', enabled: true, config: {}, secrets: ['url'], target: 'hooks.exemple.fr', last_sent_at: null, last_error: null, created_at: '', updated_at: '', ...c })
const silence = (s: Partial<Silence>): Silence => ({ id: 1, scope: 'global', rule_id: null, service: null, until: '2026-12-02T12:00:00Z', reason: null, created_by: 'Ada', created_at: '2026-12-02T10:00:00Z', active: true, ...s })
const maj = (u: Partial<MiseAJour>): MiseAJour => ({ enabled: true, repository: 'Plblsfr/plbls.fr', current: '0.4.0', latest: '0.4.0', release_url: null, checked_at: '2026-12-02T10:00:00Z', error: null, available: false, ...u })

describe('alertes : règles', () => {
  it('décrit la condition d’une règle', () => {
    expect(delaiLisible(0)).toBe('aussitôt')
    expect(delaiLisible(45)).toBe('45 s')
    expect(delaiLisible(120)).toBe('2 min')
    expect(delaiLisible(7200)).toBe('2 h')
    expect(delaiLisible(90)).toBe('1 min 30 s')
    expect(nb(conditionRegle(regle({})))).toBe('90 % ou plus pendant 5 min')
    expect(conditionRegle(regle({ kind: 'certificate', threshold: 14, for_s: 0 }))).toBe('moins de 14 jours')
    expect(conditionRegle(regle({ kind: 'service_down', threshold: null, for_s: 120, service: 'web' }))).toBe('dès que vrai pendant 2 min · service web')
    expect(conditionRegle(regle({ kind: 'deploy_failed', threshold: null, for_s: 0 }))).toBe('à chaque évènement')
  })

  it('nomme les canaux d’une règle, ou les compte sans la liste', () => {
    expect(canauxDeRegle({ channels: [] }, null)).toBe('aucun')
    expect(canauxDeRegle({ channels: [1, 2] }, null)).toBe('2 canaux')
    expect(canauxDeRegle({ channels: [1, 9] }, [canal({})])).toBe('ops, n° 9')
  })

  it('adapte seuil, délai, service et retour à la normale au genre', () => {
    const f = formRegle()
    expect(f).toMatchObject({ kind: 'service_down', for_s: 120, threshold: null, notify_resolved: true })
    const d = changerGenre({ ...f, service: 'web' }, 'disk')
    expect(d).toMatchObject({ kind: 'disk', threshold: 90, for_s: 300, service: '' })
    expect(changerGenre({ ...d, threshold: 80 }, 'memory').threshold).toBe(80)
    expect(changerGenre({ ...d, threshold: 80 }, 'certificate').threshold).toBe(14)
    const p = changerGenre({ ...f, service: 'web' }, 'deploy_failed')
    expect(p).toMatchObject({ for_s: 0, service: 'web', notify_resolved: false, threshold: null })
  })

  it('valide et rédige le corps d’une règle', () => {
    const f = { ...formRegle(regle({ channels: [3, 1, 3] })), name: '  Disque  ' }
    expect(validerRegle(f)).toEqual([])
    expect(corpsRegle(f)).toEqual({ name: 'Disque', kind: 'disk', enabled: true, severity: 'critical', threshold: 90, for_s: 300, service: null, notify_resolved: true, channels: [1, 3] })
    expect(validerRegle({ ...f, threshold: 120 })).toEqual(['Seuil : de 1 à 100 %.'])
    expect(validerRegle({ ...f, threshold: null, name: '' })).toHaveLength(2)
    expect(validerRegle({ ...f, for_s: 1.5 })).toEqual(['Délai : de 0 à 86 400 s (24 h).'])
    expect(validerRegle({ ...f, kind: 'backup_failed', threshold: null, for_s: 30 })).toEqual(['Délai : sans objet pour un évènement ponctuel.'])
    const s = corpsRegle({ ...formRegle(regle({ kind: 'container_restart', threshold: 5, for_s: 0, service: 'web' })), notify_resolved: true })
    expect(s).toMatchObject({ threshold: null, service: 'web', notify_resolved: false })
    expect(corpsRegle({ ...f, service: 'web' }).service).toBeNull()
  })
})

describe('alertes : canaux', () => {
  it('lit un canal existant sans ses secrets', () => {
    expect(formCanal(canal({ kind: 'ntfy', config: { server: 'https://ntfy.sh', topic: 'ops' }, secrets: ['token'] }))).toMatchObject({ kind: 'ntfy', server: 'https://ntfy.sh', topic: 'ops', token: '' })
    expect(formCanal(canal({ kind: 'email', config: { to: ['a@b.fr', 'c@d.fr'] }, secrets: [] })).to).toBe('a@b.fr, c@d.fr')
    expect(formCanal(canal({ kind: 'estompe_push', config: { permission: 'quai:admin' } })).permission).toBe('quai:admin')
    expect(formCanal(null, 'discord').kind).toBe('discord')
  })

  it('exige l’URL à la création, pas en modification quand elle est posée', () => {
    const f = { ...formCanal(), name: 'ops' }
    expect(validerCanal(f)).toEqual(['URL : requise.'])
    expect(validerCanal(f, canal({}))).toEqual([])
    expect(secretPose(canal({}), f, 'url')).toBe(true)
    expect(validerCanal({ ...f, kind: 'discord' }, canal({}))).toEqual(['URL : requise.'])
    expect(validerCanal({ ...f, url: 'ftp://x' })).toEqual(['URL : adresse https attendue.'])
    expect(validerCanal({ ...f, kind: 'discord', url: 'https://exemple.fr/hook' })).toHaveLength(1)
    expect(validerCanal({ ...f, url: 'https://hooks.exemple.fr/a', secret: 'court' })).toEqual(['Secret de signature : 16 caractères au moins.'])
  })

  it('valide ntfy, e-mail et push', () => {
    const f = { ...formCanal(), name: 'ops' }
    expect(validerCanal({ ...f, kind: 'ntfy', topic: 'a b' })).toHaveLength(1)
    expect(validerCanal({ ...f, kind: 'ntfy', topic: 'quai-ops' })).toEqual([])
    expect(validerCanal({ ...f, kind: 'email', to: '' })).toEqual(['Destinataires : de 1 à 10 adresses.'])
    expect(validerCanal({ ...f, kind: 'email', to: 'ops@exemple.fr, pas-une-adresse' })).toEqual(['Destinataires : adresse invalide.'])
    expect(validerCanal({ ...f, kind: 'email', to: 'ops@exemple.fr; dev@exemple.fr' })).toEqual([])
    expect(validerCanal({ ...f, kind: 'estompe_push' })).toEqual([])
  })

  it('n’envoie que les secrets saisis, efface sur demande', () => {
    const f = { ...formCanal(), name: ' ops ', url: ' https://hooks.exemple.fr/a ' }
    expect(corpsCanal(f)).toEqual({ name: 'ops', kind: 'webhook', enabled: true, config: {}, secrets: { url: 'https://hooks.exemple.fr/a' } })
    const c = canal({ secrets: ['url', 'secret'] })
    expect(corpsCanal({ ...formCanal(c) }, c).secrets).toEqual({})
    expect(corpsCanal({ ...formCanal(c), effacerSecret: true }, c).secrets).toEqual({ secret: null })
    expect(corpsCanal({ ...formCanal(c), secret: 'x'.repeat(16) }, c).secrets).toEqual({ secret: 'x'.repeat(16) })
    const n = canal({ kind: 'ntfy', config: { server: 'https://ntfy.sh', topic: 'ops' }, secrets: [] })
    expect(corpsCanal({ ...formCanal(n), server: 'https://ntfy.exemple.fr/' }, n)).toEqual({ name: 'ops', kind: 'ntfy', enabled: true, config: { server: 'https://ntfy.exemple.fr', topic: 'ops' }, secrets: {} })
    expect(corpsCanal({ ...formCanal(c), kind: 'ntfy', topic: 't' }, c).secrets).toEqual({ token: null })
    expect(corpsCanal({ ...formCanal(), kind: 'email', to: 'a@b.fr c@d.fr' }).config).toEqual({ to: ['a@b.fr', 'c@d.fr'] })
    expect(corpsCanal({ ...formCanal(), kind: 'estompe_push', permission: 'quai:operate' }).config).toEqual({ permission: 'quai:operate' })
  })

  it('propose les genres disponibles et décrit l’état d’un canal', () => {
    const c = { channels: [], available_kinds: ['webhook', 'email'] as Canal['kind'][], smtp_configured: false }
    expect(genresProposes(c)).toEqual(['webhook', 'email'])
    expect(genresProposes(c, 'estompe_push')).toEqual(['webhook', 'email', 'estompe_push'])
    expect(genresProposes(null)).toEqual([])
    expect(etatCanal(canal({ enabled: false }))).toEqual({ label: 'Désactivé', tone: '' })
    expect(etatCanal(canal({ last_error: 'HTTP 404' })).tone).toBe('dgr')
    expect(etatCanal(canal({ last_sent_at: '2026-12-02T10:00:00Z' })).tone).toBe('ok')
    expect(etatCanal(canal({})).label).toBe('Jamais utilisé')
  })

  it('rend la cause d’un envoi de test refusé', () => {
    expect(raisonEchec(new ErreurQuai(502, 'channel_failed', 'HTTP 404'), 'L’envoi de test a échoué')).toBe('L’envoi de test a échoué : HTTP 404')
    expect(raisonEchec(new ErreurQuai(503, 'unavailable', 'x'), 'Échec')).toBe('Échec')
    expect(raisonEchec(new ErreurQuai(404, 'not_found', 'canal inconnu'), 'Échec')).toBe('canal inconnu')
  })
})

describe('alertes : en cours, historique, silences', () => {
  it('nomme et relie les sujets', () => {
    expect(nomSujet('service:web')).toBe('web')
    expect(nomSujet('host:memory')).toBe('mémoire de l’hôte')
    expect(nomSujet('host:disk:/var/lib')).toBe('disque /var/lib')
    expect(nomSujet('probe:3')).toBe('sonde n° 3')
    expect(nomSujet('backup:target/2')).toBe('cible de backup n° 2')
    expect(nomSujet('quai')).toBe('Quai')
    expect(lienSujet('service:web')).toEqual({ section: 'service', id: 'web' })
    expect(lienSujet('probe:3')).toEqual({ section: 'sondes', id: '3' })
    expect(lienSujet('backup:snapshot/ab')).toEqual({ section: 'backups' })
    expect(lienSujet('host:memory')).toBeNull()
  })

  it('écrit la valeur mesurée et l’état d’une alerte', () => {
    expect(nb(valeurAlerte({ kind: 'disk', value: 93.25, threshold: 90 }))).toBe('93,3 % (seuil 90 %)')
    expect(valeurAlerte({ kind: 'certificate', value: 1, threshold: 14 })).toBe('1 jour (seuil 14 jours)')
    expect(valeurAlerte({ kind: 'container_restart', value: 3, threshold: null })).toBe('')
    expect(etatAlerte(alerte({}))).toEqual({ label: 'En cours', tone: 'dgr' })
    expect(etatAlerte(alerte({ acknowledged_at: 'x' })).label).toBe('Accusée')
    expect(etatAlerte(alerte({ silenced: true })).label).toBe('En silence')
    expect(etatAlerte(alerte({ status: 'resolved' })).tone).toBe('ok')
    expect(peutAccuser(alerte({}))).toBe(true)
    expect(peutAccuser(alerte({ acknowledged_at: 'x' }))).toBe(false)
    expect(peutAccuser(alerte({ status: 'resolved' }))).toBe(false)
  })

  it('trie les alertes en cours par gravité et l’historique par date', () => {
    const l = [alerte({ id: 1, severity: 'info' }), alerte({ id: 2, severity: 'critical', started_at: '2026-12-02T09:00:00Z' }), alerte({ id: 3, severity: 'critical', started_at: '2026-12-02T11:00:00Z' }), alerte({ id: 4, status: 'resolved', resolved_at: '2026-12-01T10:00:00Z' }), alerte({ id: 5, status: 'resolved', resolved_at: '2026-12-02T08:00:00Z' })]
    expect(alertesEnCours(l).map((a) => a.id)).toEqual([3, 2, 1])
    expect(historique(l).map((a) => a.id)).toEqual([5, 4])
  })

  it('résume la page', () => {
    expect(resumeAlertes(null).titre).toBe('Alertes')
    expect(resumeAlertes({ alerts: [], firing: 0, pending: [], silenced: false })).toEqual({ titre: 'Aucune alerte en cours', detail: '', tone: 'ok' })
    const r = resumeAlertes({ alerts: [alerte({}), alerte({ id: 2, severity: 'warning' })], firing: 2, pending: [{ rule_id: 1, subject: 'host:memory', since: '' }], silenced: true }, 1)
    expect(r).toEqual({ titre: '2 alertes en cours', detail: '1 critique · 1 en attente du délai · 1 silence actif', tone: 'dgr' })
    expect(resumeAlertes({ alerts: [alerte({ silenced: true })], firing: 1, pending: [], silenced: true }).tone).toBe('att')
  })

  it('décrit les conditions en attente du délai', () => {
    const p = attentes([{ rule_id: 1, subject: 'host:disk:/', since: '2026-12-02T10:00:00Z' }, { rule_id: 9, subject: 'quai', since: '2026-12-02T10:00:00Z' }], [regle({})], new Date('2026-12-02T10:02:00Z'))
    expect(p[0]).toEqual({ cle: '1:host:disk:/', regle: 'Disque', sujet: 'disque /', depuis: '2 min', reste: 'déclenche dans 3 min' })
    expect(p[1]).toMatchObject({ regle: 'règle n° 9', reste: 'déclenche au prochain tour' })
  })

  it('décrit, filtre et rédige les silences', () => {
    const regles = [regle({ id: 2, name: 'Mémoire' })]
    expect(porteeSilence({ rule_id: null, service: null }, regles)).toBe('Toutes les alertes')
    expect(porteeSilence({ rule_id: 2, service: null }, regles)).toBe('Règle « Mémoire »')
    expect(porteeSilence({ rule_id: 7, service: 'web' }, regles)).toBe('Règle « n° 7 » pour le service web')
    expect(porteeSilence({ rule_id: null, service: 'web' }, regles)).toBe('Service web')
    const now = new Date('2026-12-02T10:00:00Z')
    expect(resteAvant('2026-12-02T10:20:00Z', now)).toBe('encore 20 min')
    expect(resteAvant('2026-12-02T12:05:00Z', now)).toBe('encore 2 h 05')
    expect(resteAvant('2026-12-05T10:00:00Z', now)).toBe('encore 3 jours')
    expect(resteAvant('2026-12-02T09:00:00Z', now)).toBe('terminé')
    expect(silencesActifs([silence({ id: 1, until: '2026-12-02T13:00:00Z' }), silence({ id: 2, active: false }), silence({ id: 3, until: '2026-12-02T09:00:00Z' }), silence({ id: 4, until: '2026-12-02T11:00:00Z' })], now).map((s) => s.id)).toEqual([4, 1])
    const f = formSilence()
    expect(validerSilence(f)).toEqual([])
    expect(corpsSilence({ ...f, rule_id: 2, service: 'web', reason: '  ' })).toEqual({ rule_id: null, service: null, duration_s: 3600, reason: null })
    expect(validerSilence({ ...f, portee: 'rule_service' })).toEqual(['Règle : à choisir.', 'Service : à choisir.'])
    expect(corpsSilence({ ...f, portee: 'rule_service', rule_id: 2, service: 'web', reason: 'maintenance' })).toEqual({ rule_id: 2, service: 'web', duration_s: 3600, reason: 'maintenance' })
    expect(corpsSilence({ ...f, portee: 'service', rule_id: 2, service: 'web' })).toMatchObject({ rule_id: null, service: 'web' })
    expect(validerSilence({ ...f, duration_s: 30 })).toHaveLength(1)
    expect(silenceDeAlerte(alerte({}), 86400)).toEqual({ rule_id: 1, service: 'web', duration_s: 86400, reason: null })
  })

  it('annonce une mise à jour de Quai', () => {
    expect(bandeauMiseAJour(maj({}))).toBeNull()
    expect(bandeauMiseAJour(null)).toBeNull()
    expect(bandeauMiseAJour(maj({ latest: '0.5.0', available: true, release_url: 'https://github.com/r' }))).toEqual({ titre: 'Quai 0.5.0 est disponible', detail: 'version installée : 0.4.0', url: 'https://github.com/r' })
    expect(etatMiseAJour(maj({ enabled: false }))).toBe('Quai 0.4.0 · vérification des mises à jour désactivée')
    expect(etatMiseAJour(maj({ error: 'HTTP 403' }))).toBe('Quai 0.4.0 · dernière vérification en échec : HTTP 403')
    expect(etatMiseAJour(maj({ checked_at: null }))).toBe('Quai 0.4.0 · pas encore vérifiée')
    expect(etatMiseAJour(maj({}))).toMatch(/^Quai 0\.4\.0 · à jour, vérifiée le /)
  })
})
