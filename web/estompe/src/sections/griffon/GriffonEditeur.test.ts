import { fireEvent, render, waitFor } from '@testing-library/svelte'
import { describe, expect, it, vi } from 'vitest'
import GriffonEditeur from './GriffonEditeur.svelte'

const monter = (contenu: string, lectureSeule = false, plus: Record<string, unknown> = {}) => {
  const onchange = vi.fn()
  const vue = render(GriffonEditeur, {
    contenu,
    lectureSeule,
    onchange,
    existe: (t: string) => t === 'Recettes',
    image: async () => null,
    fichier: async () => null,
    inclusion: (t: string) => (t === 'Recettes' ? { titre: 'Recettes', apercu: 'Tarte aux pommes', href: '#/griffon/note/r' } : null),
    joindre: async () => null,
    apercu: async () => null,
    ...plus,
  })
  return { vue, onchange, dernier: () => onchange.mock.calls.at(-1)?.[0] as string | undefined }
}

const prose = (c: HTMLElement) => c.querySelector<HTMLElement>('.grf-prose')!

describe('éditeur de Griffon', () => {
  it('affiche le Markdown en blocs riches, liens entre notes compris', async () => {
    const { vue } = monter('# Courses\n\nVoir [[Recettes]] et [[Absente]] #maison\n\n- [x] lait 📅 2026-01-02\n\n> [!astuce] Conseil\n> Acheter tôt\n\n![[Recettes]]')
    await waitFor(() => expect(prose(vue.container)).not.toBeNull())
    expect(vue.getByRole('heading', { name: 'Courses' })).toBeInTheDocument()
    expect(vue.container.querySelector('a.grf-lien')).toHaveAttribute('href', '#/griffon/lien/Recettes')
    expect(vue.getByRole('link', { name: 'Absente' })).toHaveClass('grf-absent')
    expect(vue.container.querySelector('.grf-tag[data-tag="maison"]')).not.toBeNull()
    expect(vue.getByRole('checkbox')).toBeChecked()
    expect(vue.container.querySelector('.grf-echeance-puce')).toHaveTextContent('2 janv.')
    expect(vue.container.querySelector('.grf-callout')).toHaveAttribute('data-genre', 'astuce')
    expect(vue.getByText('Tarte aux pommes')).toBeInTheDocument()
  })

  it('cocher une tâche réécrit la ligne', async () => {
    const { vue, dernier } = monter('- [ ] lait')
    await waitFor(() => expect(vue.getByRole('checkbox')).toBeInTheDocument())
    await fireEvent.click(vue.getByRole('checkbox'))
    await waitFor(() => expect(dernier()).toBe('- [x] lait'))
  })

  it('cocher ne met pas le curseur dans le texte et ne touche que la ligne cochée', async () => {
    const { vue, dernier } = monter('- [ ] Pain\n  - [ ] Complet\n- [ ] Lait')
    await waitFor(() => expect(vue.getByRole('checkbox', { name: 'Cocher Complet' })).toBeInTheDocument())
    await fireEvent.click(vue.getByRole('checkbox', { name: 'Cocher Complet' }))
    await waitFor(() => expect(dernier()).toBe('- [ ] Pain\n  - [x] Complet\n- [ ] Lait'))
    expect(prose(vue.container).contains(document.activeElement)).toBe(false)
  })

  it('s’ouvre même quand plusieurs notes portent le même titre', async () => {
    const { vue } = monter('Un texte à lire', false, { titres: ['Courses', 'Courses', 'Idées', 'Courses'] })
    await waitFor(() => expect(prose(vue.container)).toHaveTextContent('Un texte à lire'))
    expect([...vue.container.querySelectorAll('datalist option')].map((o) => o.getAttribute('value'))).toEqual(['Courses', 'Idées'])
  })

  it('montre un fichier refusé à sa place, avec quoi faire', async () => {
    const reessayerFichier = vi.fn()
    const retirerFichier = vi.fn()
    const src = 'griffon:local/l1'
    const refus = { note: 'a', nom: 'photo.png', type: 'image/png', raison: 'Tu ne peux plus modifier cette note.', reessayer: true }
    const { vue, dernier } = monter(`Avant\n\n![](${src})\n\nAprès`, false, { refusFichiers: { [src]: refus }, reessayerFichier, retirerFichier })
    await waitFor(() => expect(vue.getByRole('alert')).toHaveTextContent('« photo.png » n’est pas joint'))
    expect(vue.getByRole('alert')).toHaveTextContent(refus.raison)
    await fireEvent.click(vue.getByRole('button', { name: 'Réessayer' }))
    expect(reessayerFichier).toHaveBeenCalledWith(src)
    await fireEvent.click(vue.getByRole('button', { name: 'Retirer' }))
    expect(retirerFichier).toHaveBeenCalledWith(src)
    await waitFor(() => expect(dernier()).toBe('Avant\n\nAprès'))
  })

  it('garde tous les fichiers choisis en une fois', async () => {
    const { vue, dernier } = monter('', false, { joindre: async (f: File) => `griffon:local/${f.name}` })
    await waitFor(() => expect(prose(vue.container)).not.toBeNull())
    const files = ['a', 'b', 'c'].map((n) => new File(['x'], n, { type: 'image/png' }))
    await fireEvent.change(vue.container.querySelector('input[type="file"]')!, { target: { files } })
    await waitFor(() => expect(dernier()?.match(/griffon:local\/\w/g)).toEqual(['griffon:local/a', 'griffon:local/b', 'griffon:local/c']))
  })

  it('ouvre un PDF joint et agrandit une image, même en lecture seule', async () => {
    const onglet = { location: { href: '' }, close: vi.fn() }
    const open = vi.spyOn(window, 'open').mockReturnValue(onglet as unknown as Window)
    const { vue } = monter('![facture.pdf](griffon:file/f1)\n\n![ticket](griffon:file/i1)', true, { image: async (s: string) => `blob:${s}` })
    await fireEvent.click(await vue.findByRole('button', { name: 'Ouvrir facture.pdf' }))
    await waitFor(() => expect(onglet.location.href).toBe('blob:griffon:file/f1'))
    expect(vue.getByRole('button', { name: 'Télécharger facture.pdf' })).toBeEnabled()
    await fireEvent.click(await vue.findByRole('button', { name: 'Agrandir ticket' }))
    expect(await vue.findByRole('dialog', { name: 'ticket' })).toBeInTheDocument()
    open.mockRestore()
  })

  it('change l’échéance avec le calendrier commun', async () => {
    const { vue, dernier } = monter('- [ ] lait 📅 2026-01-02')
    await waitFor(() => expect(vue.container.querySelector('.grf-echeance-puce .cdate-champ')).not.toBeNull())
    expect(vue.container.querySelector('.grf-echeance-puce input[type="date"]')).toBeNull()
    await fireEvent.click(vue.container.querySelector('.grf-echeance-puce .cdate-champ')!)
    await fireEvent.click(vue.container.querySelector('.cdate-jour[data-iso="2026-01-15"]')!)
    await waitFor(() => expect(dernier()).toBe('- [ ] lait 📅 2026-01-15'))
    expect(vue.container.querySelector('.grf-echeance-puce')).toHaveTextContent('15 janv.')
  })

  it('la dictée remplace son texte au fil de la voix et publie le Markdown', async () => {
    const { vue, dernier } = monter('Bonjour')
    await waitFor(() => expect(prose(vue.container)).not.toBeNull())
    const ecrire = vue.component.dicter()
    expect(ecrire('à')).toBe(true)
    expect(ecrire('à tous')).toBe(true)
    await waitFor(() => expect(dernier()).toBe('Bonjour à tous'))
    await vue.rerender({ contenu: 'Autre chose' })
    expect(ecrire('à tous et à')).toBe(false)
    expect(dernier()).toBe('Bonjour à tous')
  })

  it('reprend le contenu reçu d’ailleurs sans le republier', async () => {
    const { vue, onchange } = monter('Avant')
    await waitFor(() => expect(prose(vue.container)).toHaveTextContent('Avant'))
    await vue.rerender({ contenu: '## Après' })
    await waitFor(() => expect(vue.getByRole('heading', { name: 'Après' })).toBeInTheDocument())
    expect(onchange).not.toHaveBeenCalled()
  })

  it('ne propose aucune édition en lecture seule', async () => {
    const { vue, onchange } = monter('Bonjour\n\n- [ ] tâche 📅 2026-01-02', true)
    await waitFor(() => expect(prose(vue.container)).not.toBeNull())
    expect(prose(vue.container)).toHaveAttribute('contenteditable', 'false')
    expect(vue.container.querySelector('.grf-echeance-puce')).toHaveTextContent('2 janv.')
    expect(vue.container.querySelector('.grf-echeance-puce button')).toBeNull()
    await fireEvent.click(vue.getByRole('checkbox'))
    expect(vue.getByRole('checkbox')).not.toBeChecked()
    expect(onchange).not.toHaveBeenCalled()
    expect(vue.queryByRole('button', { name: 'Options du bloc' })).toBeNull()
  })
})
