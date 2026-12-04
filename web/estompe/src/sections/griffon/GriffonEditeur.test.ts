import { fireEvent, render, waitFor } from '@testing-library/svelte'
import { describe, expect, it, vi } from 'vitest'
import GriffonEditeur from './GriffonEditeur.svelte'

const monter = (contenu: string, lectureSeule = false) => {
  const onchange = vi.fn()
  const vue = render(GriffonEditeur, {
    contenu,
    lectureSeule,
    onchange,
    existe: (t: string) => t === 'Recettes',
    image: async () => null,
    inclusion: () => null,
    joindre: async () => null,
    apercu: async () => null,
  })
  return { vue, onchange, dernier: () => onchange.mock.calls.at(-1)?.[0] as string | undefined }
}

describe('éditeur de blocs', () => {
  it('affiche le rendu des blocs, liens entre notes compris', () => {
    const { vue } = monter('# Courses\n\nVoir [[Recettes]] et [[Absente]]\n\n- [x] lait')
    expect(vue.getByRole('heading', { name: 'Courses' })).toBeInTheDocument()
    expect(vue.getByRole('link', { name: 'Recettes' })).toHaveAttribute('href', '#/griffon/lien/Recettes')
    expect(vue.getByRole('link', { name: 'Absente' })).toHaveClass('grf-absent')
    expect(vue.getByRole('checkbox', { name: 'Tâche faite' })).toBeChecked()
  })

  it('transforme un raccourci de saisie en bloc et écrit le Markdown', async () => {
    const { vue, dernier } = monter('')
    const zone = vue.getByRole('textbox', { name: 'Bloc de texte' })
    await fireEvent.input(zone, { target: { value: '- ' } })
    await waitFor(() => expect(vue.container.querySelector('[data-type="puce"]')).not.toBeNull())
    const puce = vue.container.querySelector<HTMLTextAreaElement>('[data-type="puce"] textarea')!
    await fireEvent.input(puce, { target: { value: 'pain' } })
    expect(dernier()).toBe('- pain')
  })

  it('coupe le bloc sur Entrée et garde le type de liste', async () => {
    const { vue, dernier } = monter('')
    const zone = vue.getByRole('textbox', { name: 'Bloc de texte' })
    await fireEvent.input(zone, { target: { value: '[ ] appeler' } })
    const tache = await waitFor(() => vue.container.querySelector<HTMLTextAreaElement>('[data-type="tache"] textarea')!)
    tache.setSelectionRange(tache.value.length, tache.value.length)
    await fireEvent.keyDown(tache, { key: 'Enter' })
    await waitFor(() => expect(vue.container.querySelectorAll('[data-type="tache"]')).toHaveLength(2))
    const seconde = vue.container.querySelectorAll<HTMLTextAreaElement>('[data-type="tache"] textarea')
    await fireEvent.input(seconde[seconde.length - 1], { target: { value: 'écrire' } })
    expect(dernier()).toBe('- [ ] appeler\n- [ ] écrire')
  })

  it('coche une tâche en lecture et réécrit la ligne', async () => {
    const { vue, dernier } = monter('- [ ] lait')
    await fireEvent.click(vue.getByRole('checkbox', { name: 'Tâche à faire' }))
    expect(dernier()).toBe('- [x] lait')
  })

  it('passe un bloc écrit en édition au premier appui et garde le focus', async () => {
    const { vue, dernier } = monter('Bonjour\n\nSuite')
    await fireEvent.mouseDown(vue.getByText('Bonjour'))
    const zone = vue.getByRole('textbox', { name: 'Bloc de texte' })
    expect(zone).toHaveFocus()
    expect(zone).toHaveValue('Bonjour')
    await fireEvent.input(zone, { target: { value: 'Bonjour toi' } })
    expect(dernier()).toBe('Bonjour toi\n\nSuite')
  })

  it('« / » ouvre une liste filtrée sans quitter le bloc, Entrée la choisit', async () => {
    const { vue, dernier } = monter('')
    const zone = vue.getByRole('textbox', { name: 'Bloc de texte' })
    zone.focus()
    await fireEvent.input(zone, { target: { value: '/tâ' } })
    expect(vue.getAllByRole('option').map((o) => o.textContent)).toEqual(['Tâche', 'Citation'])
    expect(zone).toHaveFocus()
    await fireEvent.keyDown(zone, { key: 'Enter' })
    await waitFor(() => expect(vue.queryByRole('listbox')).toBeNull())
    const tache = vue.container.querySelector<HTMLTextAreaElement>('[data-type="tache"] textarea')!
    expect(tache).toHaveFocus()
    expect(tache).toHaveValue('')
    await fireEvent.input(tache, { target: { value: 'pain' } })
    expect(dernier()).toBe('- [ ] pain')
  })

  it('Échap ferme la liste et garde le texte tapé', async () => {
    const { vue } = monter('')
    const zone = vue.getByRole('textbox', { name: 'Bloc de texte' })
    zone.focus()
    await fireEvent.input(zone, { target: { value: '/' } })
    expect(vue.getByRole('listbox', { name: 'Type de bloc' })).toBeInTheDocument()
    await fireEvent.keyDown(zone, { key: 'Escape' })
    expect(vue.queryByRole('listbox')).toBeNull()
    expect(zone).toHaveValue('/')
  })

  it('ne propose aucune édition en lecture seule', () => {
    const { vue } = monter('Bonjour', true)
    expect(vue.queryByRole('textbox')).toBeNull()
    expect(vue.queryByRole('button', { name: 'Options du bloc' })).toBeNull()
  })
})
