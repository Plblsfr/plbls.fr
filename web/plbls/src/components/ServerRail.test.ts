import { render } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { createRawSnippet } from 'svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { app } from '../../../apps/estompe/lib/store.svelte'
import type { ModeNav } from '../../../socle/lib/rail'
import ServerRail from './ServerRail.svelte'

const deplie = createRawSnippet<[string | undefined]>((id) => ({ render: () => `<p>Salons de ${id()}</p>` }))
const afficher = (mode: ModeNav, replie = false) => render(ServerRail, { mode, replie, onadd: vi.fn(), onserver: vi.fn(), onbascule: vi.fn(), deplie })

describe('ServerRail', () => {
  beforeEach(() => { Element.prototype.scrollIntoView ??= () => {}; app.servers = [{ id: 'a', name: 'La Bande' }, { id: 'b', name: 'Club photo' }] as typeof app.servers })
  afterEach(() => { app.servers = [] })

  it('déplie les salons d’un serveur sous son nom en arbre', async () => {
    const vue = afficher('arbre')
    expect(vue.getByRole('button', { name: /^Rechercher/ })).toBeInTheDocument()
    expect(vue.queryByText('Salons de b')).toBeNull()
    await userEvent.click(vue.getByRole('button', { name: 'Déplier Club photo' }))
    expect(vue.getByText('Salons de b')).toBeInTheDocument()
    expect(vue.getByRole('button', { name: 'Replier Club photo' })).toHaveAttribute('aria-expanded', 'true')
  })

  it.each([['arbre', true], ['classique', false], ['espaces', false]] as const)('ne déplie rien en %s, replié : %s', (mode, replie) => {
    const vue = afficher(mode, replie)
    expect(vue.getByRole('link', { name: 'Club photo' })).toBeInTheDocument()
    expect(vue.queryByRole('button', { name: 'Déplier Club photo' })).toBeNull()
  })
})
