import { render, within } from '@testing-library/svelte'
import { afterEach, describe, expect, it } from 'vitest'
import { parseHash, router } from '../lib/route.svelte'
import { ongletsService } from '../lib/ongletsservice'
import ServiceNav from './ServiceNav.svelte'

const aller = (hash: string) => { router.current = parseHash(hash) }
const afficher = () => render(ServiceNav, { service: ongletsService(router.current)! })
const onglets = (vue: { container: HTMLElement }, nom: string) =>
  within(within(vue.container).getByRole('navigation', { name: nom })).getAllByRole('link').map((a) => [a.textContent?.trim(), a.getAttribute('href'), a.getAttribute('aria-current')])

describe('ServiceNav', () => {
  afterEach(() => aller(''))

  it('donne à Tirelire ses quatre onglets', () => {
    aller('#/tirelire')
    const vue = afficher()
    expect(vue.getByRole('heading', { name: 'Tirelire' })).toBeInTheDocument()
    expect(onglets(vue, 'Tirelire')).toEqual([
      ['Mois', '#/tirelire', 'page'], ['Évolution', '#/tirelire/evolution', null], ['Abonnements', '#/tirelire/abonnements', null], ['Importer', '#/tirelire/import', null],
    ])
  })

  it('garde Mois actif sur le détail d’une catégorie et Importer sur le réglage des périodes', () => {
    aller('#/tirelire/categorie/courses?periode=2026-11-01')
    const vue = afficher()
    expect(within(vue.getByRole('navigation', { name: 'Tirelire' })).getByRole('link', { name: 'Mois' })).toHaveAttribute('aria-current', 'page')
    vue.unmount()
    aller('#/tirelire/reglages')
    const reglages = afficher()
    expect(onglets(reglages, 'Tirelire').filter(([, , courant]) => courant === 'page')).toEqual([['Importer', '#/tirelire/import', 'page']])
  })

  it('donne à Griffon ses trois liens et garde Notes actif sur une note', () => {
    aller('#/griffon/note/abc')
    const vue = afficher()
    expect(onglets(vue, 'Griffon')).toEqual([['Notes', '#/griffon', 'page'], ['Partagées', '#/griffon/partages', null], ['Corbeille', '#/griffon/corbeille', null]])
  })

  it('active la page Santé de Régie par défaut', () => {
    aller('#/regie')
    const vue = afficher()
    expect(onglets(vue, 'Régie')[0]).toEqual(['Santé', '#/regie', 'page'])
  })

  it('ne donne aucun onglet hors d’un service', () => {
    aller('#/')
    expect(ongletsService(router.current)).toBeUndefined()
  })
})
