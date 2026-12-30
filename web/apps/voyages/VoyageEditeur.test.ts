import { fireEvent, render } from '@testing-library/svelte'
import { tick } from 'svelte'
import { expect, it, vi } from 'vitest'
import { voyagesApi } from './api'
import { depotMemoire } from './depot'
import { etapesEssai, ID_VOYAGE, voyageEssai } from './essais'
import VoyageEditeur from './VoyageEditeur.svelte'

vi.mock('./Carte.svelte', async () => ({ default: (await import('./essais-carte.svelte')).default }))

it('ouvre le voyage une seule fois sans boucler sur ses propres écritures', async () => {
  const lire = vi.spyOn(voyagesApi, 'lire').mockResolvedValue(voyageEssai)
  const vehicules = vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  render(VoyageEditeur, { id: ID_VOYAGE })
  for (let i = 0; i < 10; i++) { await new Promise((r) => setTimeout(r, 0)); await tick() }
  expect(lire).toHaveBeenCalledTimes(1)
  expect(vehicules).toHaveBeenCalledTimes(1)
})

it('ajoute une nuit sans lieu réglée sur l’heure d’arrivée à l’hôtel', async () => {
  const voyage = { ...voyageEssai, etapes: [etapesEssai[0], { ...etapesEssai[3], position: 1 }], calcul: null }
  vi.spyOn(voyagesApi, 'lire').mockResolvedValue(voyage)
  vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  vi.spyOn(voyagesApi, 'calculer').mockRejectedValue(new Error('sans calcul'))
  const remplacer = vi.spyOn(voyagesApi, 'remplacerEtapes').mockResolvedValue(voyage)
  const vue = render(VoyageEditeur, { id: ID_VOYAGE })
  await fireEvent.click(await vue.findByRole('button', { name: 'Ajouter une nuit' }))
  expect(vue.getByRole('button', { name: 'Nuit' }).getAttribute('aria-pressed')).toBe('true')
  const heure = vue.getByLabelText('Arriver à l’hôtel vers')
  expect(heure.textContent).toContain('19:00')
  await fireEvent.click(heure)
  await fireEvent.click(vue.getByRole('button', { name: '18 h' }))
  await fireEvent.click(vue.getByRole('button', { name: '30 min' }))
  await fireEvent.click(vue.getByRole('button', { name: 'OK' }))
  expect(heure.textContent).toContain('18:30')
  await fireEvent.click(vue.getByRole('button', { name: 'Ajouter l’étape' }))
  expect(remplacer).toHaveBeenCalledTimes(1)
  const etapes = remplacer.mock.calls[0][1]
  expect(etapes.map((e) => e.type)).toEqual(['depart', 'nuit', 'destination'])
  expect(etapes[1]).toMatchObject({ lat: null, lon: null, nuit: { heure_limite: '18:30' } })
})

it('garde le prix du carburant saisi sans véhicule et le propose à la saisie suivante', async () => {
  const sansVehicule = { ...voyageEssai, vehicule_id: null, vehicule: null, calcul: { ...voyageEssai.calcul!, vehicule: null, jours: voyageEssai.calcul!.jours.map((j) => ({ ...j, carburant: null })) } }
  vi.spyOn(voyagesApi, 'lire').mockResolvedValue(sansVehicule)
  vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  vi.spyOn(voyagesApi, 'calculer').mockResolvedValue(sansVehicule.calcul)
  const modifier = vi.spyOn(voyagesApi, 'modifier').mockResolvedValue({ ...sansVehicule, prix_litre_manuel_mil: 1799 })
  const vue = render(VoyageEditeur, { id: ID_VOYAGE })
  const [bouton] = await vue.findAllByRole('button', { name: 'Modifier le prix du carburant' })
  await fireEvent.click(bouton)
  await fireEvent.input(vue.getByLabelText('Prix du carburant pour tout le voyage (€/L)'), { target: { value: '1,799' } })
  await fireEvent.click(vue.getByRole('button', { name: 'OK' }))
  expect(modifier).toHaveBeenCalledWith(ID_VOYAGE, { prix_litre_manuel_mil: 1799 })
  expect((await vue.findAllByText(/1,799 €\/L · saisi/)).length).toBeGreaterThan(0)
  expect(vue.getAllByRole('button', { name: 'Choisir ma voiture' }).length).toBeGreaterThan(0)
  await fireEvent.click(vue.getAllByRole('button', { name: 'Modifier le prix du carburant' })[0])
  expect((vue.getByLabelText('Prix du carburant pour tout le voyage (€/L)') as HTMLInputElement).value).toBe('1,799')
})

it('affiche le coût du carburant calculé sans véhicule avec la consommation par défaut', async () => {
  const sansVehicule = { ...voyageEssai, vehicule_id: null, vehicule: null, prix_litre_manuel_mil: 6000, calcul: { ...voyageEssai.calcul!, vehicule: null, jours: voyageEssai.calcul!.jours.map((j) => ({ ...j, carburant: { litres: 30, prix_litre_mil: 6000, source: 'manuel' as const, stations: 0, montant_cents: 18000, conso_l_100: 6.5, par_defaut: true } })) } }
  vi.spyOn(voyagesApi, 'lire').mockResolvedValue(sansVehicule)
  vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  vi.spyOn(voyagesApi, 'calculer').mockResolvedValue(sansVehicule.calcul)
  const vue = render(VoyageEditeur, { id: ID_VOYAGE })
  expect((await vue.findAllByText(/6,000 €\/L · saisi · 6,5 L\/100 par défaut/)).length).toBeGreaterThan(0)
  expect(vue.getAllByText('180,00 €').length).toBeGreaterThan(0)
})

it('affiche tout le voyage sur plusieurs jours puis revient à un jour', async () => {
  vi.spyOn(voyagesApi, 'lire').mockResolvedValue(voyageEssai)
  vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  const vue = render(VoyageEditeur, { id: ID_VOYAGE })
  const tout = await vue.findByRole('tab', { name: 'Tout le voyage' })
  await fireEvent.click(tout)
  expect(tout.getAttribute('aria-selected')).toBe('true')
  const jours = vue.getAllByRole('listitem').filter((li) => li.closest('.voy-jours-liste'))
  expect(jours).toHaveLength(voyageEssai.calcul!.jours.length)
  expect(vue.getByText('Tout le voyage', { selector: '.voy-cout-total .voy-lab' })).toBeTruthy()
  await fireEvent.click(jours[1].querySelector('button')!)
  expect(tout.getAttribute('aria-selected')).toBe('false')
  expect(vue.getAllByRole('tab')[2].getAttribute('aria-selected')).toBe('true')
})

it('dit que le prix du carburant manque au lieu de compter zéro', async () => {
  const sansPrix = { ...voyageEssai, calcul: { ...voyageEssai.calcul!, jours: voyageEssai.calcul!.jours.map((j) => ({ ...j, carburant: { litres: 30, prix_litre_mil: 0, source: 'aucune' as const, stations: 0, montant_cents: 0 } })) } }
  vi.spyOn(voyagesApi, 'lire').mockResolvedValue(sansPrix)
  vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  const vue = render(VoyageEditeur, { id: ID_VOYAGE })
  expect((await vue.findAllByText('Prix inconnu')).length).toBeGreaterThan(0)
  expect(vue.getAllByText('hors carburant').length).toBeGreaterThan(0)
  expect(vue.queryByText(/0,000 €\/L/)).toBeNull()
  expect(vue.queryByText(/Sans péage/)).toBeNull()
})

it('nomme tout seul un « Nouveau voyage » dès que ses deux villes sont posées, sans attendre le calcul', async () => {
  const neuf = { ...voyageEssai, titre: 'Nouveau voyage', etapes: [etapesEssai[0]], calcul: null }
  const complet = { ...neuf, etapes: [etapesEssai[0], etapesEssai[3]] }
  vi.spyOn(voyagesApi, 'lire').mockResolvedValue(neuf)
  vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  vi.spyOn(voyagesApi, 'remplacerEtapes').mockResolvedValue(complet)
  const modifier = vi.spyOn(voyagesApi, 'modifier').mockResolvedValue({ ...complet, titre: 'Lyon, Biarritz' })
  vi.spyOn(voyagesApi, 'calculer').mockReturnValue(new Promise(() => {}))
  const etat = new (await import('./voyages.svelte')).EtatVoyages(voyagesApi, () => depotMemoire())
  await etat.ouvrir(neuf.id)
  await etat.remplacerEtapes(complet.etapes)
  expect(modifier).toHaveBeenCalledWith(neuf.id, { titre: 'Lyon, Biarritz' })
  expect(etat.ouvert?.titre).toBe('Lyon, Biarritz')
  expect(etat.calcul).toBe('en_cours')
})
