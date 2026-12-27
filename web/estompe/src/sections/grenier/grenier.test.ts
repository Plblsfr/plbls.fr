import { cleanup, render } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { grenierApi } from './api'
import GrenierAdmin from './GrenierAdmin.svelte'
import { cartes, titre, type NasMesure } from './nas'

describe('état du NAS', () => {
  const mesure = (over: Partial<NasMesure> = {}): NasMesure => ({
    horodatage: '2026-12-27T06:43:00+01:00',
    pi: { temperatureC: 44.8, bridage: '0x0', chargeCpu: 0.35, ramUtiliseePct: 21, uptimeS: 86400 },
    disques: [{ nom: 'sdb', temperatureC: 36, smartOk: true, secteursReallouees: 0, secteursEnAttente: 0 }],
    volume: { totalOctets: 4e12, libreOctets: 3.87e12, erreursBtrfs: 0 },
    onduleur: { etat: 'OL', batteriePct: 99, autonomieS: 3880 },
    ...over,
  })
  const tons = (m: NasMesure) => cartes(m).map((c) => c.ton)
  const pi = (over: Partial<NasMesure['pi']>) => tons(mesure({ pi: { ...mesure().pi, ...over } }))[0]
  const disque = (over: Partial<NasMesure['disques'][number]>) => tons(mesure({ disques: [{ ...mesure().disques[0], ...over }] }))[1]
  const volume = (over: Partial<NasMesure['volume']>) => tons(mesure({ volume: { ...mesure().volume, ...over } }))[2]
  const onduleur = (etat: string | null) => tons(mesure({ onduleur: { ...mesure().onduleur, etat } }))[3]

  it('est vert pour la mesure d’exemple', () => {
    expect(tons(mesure())).toEqual(['ok', 'ok', 'ok', 'ok'])
    expect(cartes(mesure()).map((c) => c.valeur)).toEqual(['44,8 °C', '36 °C', '3,87 To libres', 'Sur secteur'])
  })

  it('suit les seuils', () => {
    expect([pi({ temperatureC: 69.9 }), pi({ temperatureC: 70 })]).toEqual(['ok', 'attention'])
    expect([pi({ bridage: '0x50005' }), pi({ bridage: '0x50000' })]).toEqual(['attention', 'ok'])
    expect([44.9, 45, 49.9, 50].map((temperatureC) => disque({ temperatureC }))).toEqual(['ok', 'attention', 'attention', 'danger'])
    expect([disque({ secteursReallouees: 1 }), disque({ secteursEnAttente: 2 }), disque({ smartOk: false })]).toEqual(['attention', 'attention', 'danger'])
    expect([volume({ libreOctets: 0.6e12 }), volume({ libreOctets: 0.59e12 }), volume({ erreursBtrfs: 1 })]).toEqual(['ok', 'attention', 'danger'])
    expect(['OL', 'OL CHRG', 'OB DISCHRG', 'LB'].map(onduleur)).toEqual(['ok', 'attention', 'danger', 'danger'])
  })

  it('résume le nombre de points', () => {
    const chaud = { ...mesure().disques[0], temperatureC: 46 }
    expect(titre(cartes(mesure()))).toBe('Tout va bien')
    expect(titre(cartes(mesure({ disques: [chaud] })))).toBe('1 point à surveiller')
    expect(titre(cartes(mesure({ disques: [chaud], volume: { ...mesure().volume, erreursBtrfs: 1 } })))).toBe('2 points à régler')
  })

  it('signale une valeur illisible sans masquer un état plus grave', () => {
    expect([pi({ temperatureC: null }), onduleur(null), disque({ temperatureC: null, smartOk: false })]).toEqual(['attention', 'attention', 'danger'])
  })

  it('affiche la dernière mesure, puis le silence du NAS', async () => {
    const recue = '2026-12-27T05:43:00.000Z'
    const derniere = vi.spyOn(grenierApi, 'derniere').mockResolvedValue({ received_at: recue, age: 20, measurement: mesure() })
    vi.spyOn(grenierApi, 'historique').mockResolvedValue({ period: '24h', step: 300, points: [] })
    const page = render(GrenierAdmin)
    await vi.waitFor(() => expect(page.getByRole('status').textContent).toContain('Tout va bien'))
    expect(page.container.querySelectorAll('details')).toHaveLength(4)
    expect(page.container.querySelectorAll('details[open]')).toHaveLength(0)
    expect(page.container.querySelectorAll('.mini-courbe')).toHaveLength(3)
    cleanup()
    derniere.mockResolvedValue({ received_at: recue, age: 360, measurement: mesure() })
    const muette = render(GrenierAdmin)
    await vi.waitFor(() => expect(muette.getByRole('status').textContent).toContain('Aucune mesure depuis 6 min'))
  })
})

afterEach(() => { vi.restoreAllMocks() })
