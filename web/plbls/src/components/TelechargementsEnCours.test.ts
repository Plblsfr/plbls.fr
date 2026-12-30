import { fireEvent, render, screen } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { telechargements } from '../../../socle/lib/telechargements.svelte'
import TelechargementsEnCours from './TelechargementsEnCours.svelte'

afterEach(() => { telechargements.liste = [] })

describe('TelechargementsEnCours', () => {
  it('montre l’avancement, le débit et le temps restant, et permet d’annuler', async () => {
    const annuler = vi.fn()
    telechargements.liste = [
      { id: 1, nom: 'Film.mkv', recu: 40 * 1024 ** 2, total: 100 * 1024 ** 2, debut: 0, debit: 10 * 1024 ** 2, annuler },
      { id: 2, nom: 'en-attente.pdf', recu: 0, total: null, debut: null, debit: 0, annuler: vi.fn() },
    ]
    render(TelechargementsEnCours)
    expect(screen.getByText('Film.mkv')).toBeInTheDocument()
    expect(screen.getByText('40 Mo sur 100 Mo · 10 Mo/s · encore 6 s')).toBeInTheDocument()
    expect(screen.queryByText('en-attente.pdf')).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Annuler le téléchargement de Film.mkv' }))
    expect(annuler).toHaveBeenCalledOnce()
  })
})
