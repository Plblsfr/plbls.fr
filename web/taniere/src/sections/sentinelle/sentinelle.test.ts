import { cleanup, fireEvent, render } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { router } from '../../lib/route.svelte'
import { sentinelleApi, type Anomalie, type Apercu, type Ligne } from './api'
import { filtresDe, lire, moment, parJour, titre } from './phrases'
import Journal from './Journal.svelte'
import SentinelleAdmin from './SentinelleAdmin.svelte'

const AT = '2026-12-28T10:00:00Z'
const anomalie = (plus: Partial<Anomalie> = {}): Anomalie => ({ id: 1, rule: 'refused', subject: '203.0.113.7', account: false, title: '203.0.113.7 insiste malgré les refus', detail: 'Jusqu’à 45 refus en 10 minutes', since: AT, last: AT, count: 45, once: false, active: true, ...plus })
const ligne = (plus: Partial<Ligne> = {}): Ligne => ({
  id: 9, at: AT, source: 'tirelire', level: 'ERROR', target: 'requete', message: 'requête en échec', request: 'r1', method: 'GET', path: '/notes/1', route: '/notes/{id}',
  status: 500, duration_ms: 12.5, ip: '203.0.113.7', agent: 'Firefox', user: 'sub-1', details: null, seen: null, ended_at: null, ...plus,
})
const apercu = (plus: Partial<Apercu> = {}): Apercu => ({
  period: '24h', step: 900, anomalies: [anomalie()], points: [{ at: AT, errors: 1, refused: 45 }], errors: [{ source: 'tirelire', text: 'GET /notes/{id} 500', count: 1, last: AT }],
  services: [{ source: 'tirelire', requests: 120, errors: 1, refused: 45, p95_ms: 30.2, last: AT }], ...plus,
})

describe('sentinelle', () => {
  beforeEach(() => {
    location.hash = '#/securite'
    vi.spyOn(sentinelleApi, 'failles').mockResolvedValue({ elements: [], flaws: [] })
  })
  afterEach(() => { cleanup(); vi.restoreAllMocks() })

  it('résume les anomalies en cours', () => {
    expect(titre([])).toBe('Rien d’anormal')
    expect(titre([anomalie({ active: false })])).toBe('Rien d’anormal')
    expect(titre([anomalie(), anomalie()])).toBe('2 anomalies en cours')
    expect(titre([anomalie({ once: true })])).toBe('Rien d’anormal')
    expect(moment(anomalie({ once: true }))).toMatch(/^Le /)
    expect(filtresDe(anomalie({ rule: 'errors', subject: 'regie' }))).toMatchObject({ source: 'regie', level: 'ERROR' })
    expect(filtresDe(anomalie({ rule: 'new_ip', subject: 'sub-1', account: true }))).toMatchObject({ kind: 'connexion', user: 'sub-1', ip: undefined })
  })

  it('dit chaque ligne en clair', () => {
    const vps = (details: Record<string, unknown>, plus: Partial<Ligne> = {}) => lire(ligne({ source: 'vps', target: 'vps', level: 'INFO', user: null, details, ...plus }))
    const ssh = { genre: 'ssh', methode: 'password', objet: 'bob', session: '7' }
    expect(vps(ssh, { ip: '100.93.0.1', ended_at: '2026-12-28T11:05:00Z', seen: { before: 2, since: AT } })).toMatchObject({ titre: 'Connexion SSH de bob', faits: ['depuis 100.93.0.1 (Tailscale)', 'par mot de passe', 'pendant 1 h 05'], etat: { nom: 'Adresse connue' } })
    expect(vps({ ...ssh, appareil: 'portable' }, { ip: '100.128.0.1', seen: { before: 0, since: AT } })).toMatchObject({ faits: ['depuis portable', 'par mot de passe'], etat: { nom: 'Nouvelle adresse' } })
    expect(vps(ssh).champs).toContainEqual(['Fin', 'pas encore enregistrée'])
    expect(vps({ genre: 'ssh', objet: 'bob' }).champs.map(([nom]) => nom)).not.toContain('Fin')
    expect(vps({ genre: 'ssh_ratee', nombre: 12, adresses: 1 })).toMatchObject({ titre: '12 connexions SSH ratées', faits: ['depuis 1 adresse'] })
    expect(vps({ genre: 'sudo', objet: 'bob', vers: 'root', programme: '/usr/bin/docker' })).toMatchObject({ titre: 'bob a lancé docker', faits: ['en tant que root'] })
    expect(vps({ genre: 'commande', objet: 'bob', vers: 'root', dossier: '/srv' }, { message: 'docker ps' })).toMatchObject({ titre: 'docker ps', faits: ['par bob', 'en tant que root', 'dans /srv'] })
    expect(vps({ genre: 'commandes_en_plus', nombre: 40 }).titre).toBe('40 autres commandes en une minute, sans le détail')
    expect(vps({ genre: 'sudo', objet: 'eve' }, { level: 'WARN' }).titre).toBe('Commande sudo refusée à eve')
    expect(vps({ objet: '*:4444/tcp (nc)' }, { level: 'WARN', message: 'ajout : port ouvert' })).toMatchObject({ titre: 'Ajout : port ouvert', faits: ['*:4444/tcp (nc)'] })
    expect(lire(ligne(), () => 'Camille')).toMatchObject({ titre: 'GET /notes/1', faits: ['Erreur du service (500)', '12,5 ms', 'Camille'] })
    expect(lire(ligne({ target: 'connexion', message: 'connexion ratée', details: { genre: 'LOGIN_ERROR', erreur: 'invalid_user_credentials', client: 'plbls' } }), () => 'Camille')).toMatchObject({ titre: 'Connexion ratée : Camille', faits: ['mot de passe faux', 'depuis 203.0.113.7', 'sur plbls'] })
    expect(lire(ligne({ target: 'action', message: 'rule.allow', details: { cible: 'permission x' } })).titre).toBe('Droit donné : permission x')
    expect(lire(ligne({ target: 'panique', message: 'panicked' })).faits).toEqual(['panicked'])
    expect(lire(ligne({ target: 'aegis', message: 'nul', details: { regle: 3 } })).champs).toContainEqual(['regle', '3'])
  })

  it('range les lignes par jour', () => {
    const jours = ['2026-12-28T10:00:00', '2026-12-28T09:00:00', '2026-12-27T10:00:00', '2026-12-20T10:00:00']
    expect(parJour(jours.map((at) => ligne({ at })), new Date('2026-12-28T12:00:00')).map((g) => [g.titre, g.lignes.length])).toEqual([['Aujourd’hui', 2], ['Hier', 1], ['Dimanche 20 décembre', 1]])
  })

  it('« Voir » filtre le journal, la suite s’ajoute et un filtre se retire', async () => {
    vi.spyOn(sentinelleApi, 'apercu').mockResolvedValue(apercu())
    const journal = vi.spyOn(sentinelleApi, 'journal').mockImplementation(async (f) => ({ retention: { routine_days: 7, days: 30 }, more: !f.before, logs: [ligne({ id: f.before ? 8 : 9 })] }))
    const vue = render(SentinelleAdmin)
    await vi.waitFor(() => expect(vue.getByRole('status').textContent).toBe('1 anomalie en cours'))
    router.go(vue.getByRole('link', { name: /^Voir les lignes : 203/ }).getAttribute('href')!)
    vue.unmount()
    expect(router.parametre('ip')).toBe('203.0.113.7')
    const page = render(Journal)
    await vi.waitFor(() => expect(journal.mock.lastCall?.[0]).toMatchObject({ ip: '203.0.113.7', source: '' }))
    await fireEvent.click(await page.findByRole('button', { name: 'Afficher la suite' }))
    await vi.waitFor(() => expect(page.container.querySelectorAll('details')).toHaveLength(2))
    expect(journal.mock.lastCall?.[0]).toMatchObject({ ip: '203.0.113.7', before: '9' })
    await fireEvent.click(page.getByRole('button', { name: /^Retirer le filtre Adresse/ }))
    expect(router.parametre('ip')).toBe('')
  })

  it('montre les failles, d’abord les premières, et les analyses en retard', async () => {
    vi.spyOn(sentinelleApi, 'apercu').mockResolvedValue(apercu())
    vi.spyOn(sentinelleApi, 'journal').mockResolvedValue({ more: false, logs: [], retention: { routine_days: 7, days: 30 } })
    const faille = (n: number) => ({ id: `CVE-2026-${n}`, package: 'openssl', version: '3.0', fixed: n ? '3.1' : '', severity: 'HIGH' as const, title: 't', since: AT, elements: ['Image web'] })
    vi.mocked(sentinelleApi.failles).mockResolvedValue({ elements: [{ name: 'Image web', at: AT, stale: true }], flaws: Array.from({ length: 10 }, (_, n) => faille(n)) })
    const page = render(SentinelleAdmin)
    await page.findByText('Pas d’analyse depuis plus de 3 jours : Image web.')
    expect(page.getAllByText('Grave')).toHaveLength(8)
    expect(page.getAllByText(/Pas encore de correction/)).toHaveLength(1)
    await fireEvent.click(page.getByRole('button', { name: 'Afficher les 10 failles' }))
    expect(page.getAllByText('Grave')).toHaveLength(10)
  })

  it('dit quand aucun service n’a encore envoyé de journaux', async () => {
    vi.spyOn(sentinelleApi, 'apercu').mockResolvedValue(apercu({ services: [], anomalies: [], errors: [] }))
    const page = render(SentinelleAdmin)
    await page.findByText('Aucun service n’a encore envoyé ses journaux.')
  })
})
