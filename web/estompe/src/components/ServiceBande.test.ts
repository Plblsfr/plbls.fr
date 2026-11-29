import { render, within } from '@testing-library/svelte'
import { afterEach, describe, expect, it } from 'vitest'
import { parseHash, router } from '../lib/route.svelte'
import ServiceBande from './ServiceBande.svelte'

const aller = (hash: string) => { router.current = parseHash(hash) }
const onglets = (vue: { container: HTMLElement }, nom: string) =>
  within(within(vue.container).getByRole('navigation', { name: nom })).getAllByRole('link').map((a) => [a.textContent?.trim(), a.getAttribute('href'), a.getAttribute('aria-current')])

describe('ServiceBande', () => {
  afterEach(() => aller(''))

  it('donne à Tirelire ses cinq onglets puis ses outils', () => {
    aller('#/tirelire')
    const vue = render(ServiceBande, { onmenu: () => {} })
    expect(vue.getByText('Tirelire', { selector: '.svc-titre' })).toBeInTheDocument()
    expect(onglets(vue, 'Tirelire')).toEqual([
      ['Accueil', '#/tirelire', 'page'], ['Mois', '#/tirelire/mois', null], ['Évolution', '#/tirelire/evolution', null], ['Habitudes', '#/tirelire/habitudes', null], ['Opérations', '#/tirelire/operations', null],
      ['À classer', '#/tirelire/a-classer', null], ['Catégories et règles', '#/tirelire/categories', null], ['Import', '#/tirelire/import', null],
    ])
  })

  it('garde Opérations actif sur le détail d’une opération et active l’outil ouvert seul', () => {
    aller('#/tirelire/operations/3')
    const vue = render(ServiceBande, { onmenu: () => {} })
    expect(within(vue.getByRole('navigation', { name: 'Tirelire' })).getByRole('link', { name: 'Opérations' })).toHaveAttribute('aria-current', 'page')
    vue.unmount()
    aller('#/tirelire/import')
    const outil = render(ServiceBande, { onmenu: () => {} })
    expect(onglets(outil, 'Tirelire').filter(([, , courant]) => courant === 'page')).toEqual([['Import', '#/tirelire/import', 'page']])
  })

  it('active la page Santé de Régie par défaut', () => {
    aller('#/regie')
    const vue = render(ServiceBande, { onmenu: () => {} })
    expect(onglets(vue, 'Régie')[0]).toEqual(['Santé', '#/regie', 'page'])
  })

  it('n’affiche rien hors d’un service', () => {
    aller('#/')
    const vue = render(ServiceBande, { onmenu: () => {} })
    expect(vue.queryByRole('navigation')).toBeNull()
  })
})
