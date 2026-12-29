import { render, screen } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import Attente from './Attente.svelte'

const s = (n: number) => vi.advanceTimersByTimeAsync(n * 1000)
const bouton = () => screen.queryByRole('button', { name: 'Réessayer' })

describe('Attente', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    vi.useRealTimers()
    vi.restoreAllMocks()
  })

  it('attend sans bouton, puis dit que c’est long au bout de dix secondes', async () => {
    const reessayer = vi.fn()
    render(Attente, { texte: 'Chargement des notes…', reessayer })
    expect(screen.getByText('Chargement des notes…')).toBeInTheDocument()
    await s(9)
    expect(bouton()).toBeNull()
    await s(1.1)
    expect(screen.getByText('C’est plus long que d’habitude.')).toBeInTheDocument()
    expect(reessayer).not.toHaveBeenCalled()
    bouton()!.click()
    await s(0)
    expect(reessayer).toHaveBeenCalledOnce()
    expect(bouton()).toBeNull()
  })

  it('en panne, réessaie toutes les dix secondes et reste affiché pendant l’essai', async () => {
    let finir = () => {}
    const vue = render(Attente, { titre: 'Tirelire ne répond pas', erreur: true, reessayer: () => essai() })
    const essai = vi.fn(() => {
      void vue.rerender({ erreur: null })
      return new Promise<void>((r) => (finir = r))
    })
    expect(screen.getByRole('alert')).toHaveTextContent('Tirelire ne répond pas')
    await s(10.1)
    expect(essai).toHaveBeenCalledOnce()
    expect(screen.getByRole('alert')).toHaveTextContent('Tirelire ne répond pas')
    await s(30)
    expect(essai).toHaveBeenCalledOnce()
    await vue.rerender({ erreur: true })
    finir()
    await s(1.1)
    expect(essai).toHaveBeenCalledTimes(2)
    finir()
    await s(0.1)
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('ne redemande rien app cachée, et tout de suite au retour', async () => {
    const reessayer = vi.fn()
    const cachee = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true)
    render(Attente, { erreur: 'Impossible de lire tes notes.', reessayer })
    await s(60)
    expect(reessayer).not.toHaveBeenCalled()
    cachee.mockReturnValue(false)
    document.dispatchEvent(new Event('visibilitychange'))
    window.dispatchEvent(new Event('focus'))
    await s(0)
    expect(reessayer).toHaveBeenCalledOnce()
  })
})
