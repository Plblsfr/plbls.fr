import { render, waitFor } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { voyagesApi } from '../sections/escale/api'
import SettingsVirage from './SettingsVirage.svelte'

vi.mock('../sections/escale/api', () => ({ escaleOn: () => true, voyagesApi: { invitationVirage: vi.fn() } }))

const invitation = vi.mocked(voyagesApi.invitationVirage)
const LIEN = 'https://play.google.com/apps/internaltest/123'

describe('carte Virage des Paramètres', () => {
  beforeEach(() => { invitation.mockReset() })
  afterEach(() => { vi.restoreAllMocks() })

  it('montre un QR code et le lien hors Android', async () => {
    invitation.mockResolvedValue({ url: LIEN })
    const vue = render(SettingsVirage)
    expect(await vue.findByRole('img', { name: /QR code/ })).toBeInTheDocument()
    expect(vue.getByRole('link', { name: 'Ouvrir l’invitation' })).toHaveAttribute('href', LIEN)
  })

  it('montre seulement le bouton d’installation sur Android', async () => {
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (Linux; Android 16)')
    invitation.mockResolvedValue({ url: LIEN })
    const vue = render(SettingsVirage)
    expect(await vue.findByRole('link', { name: 'Installer Virage' })).toHaveAttribute('href', LIEN)
    expect(vue.queryByRole('img')).toBeNull()
  })

  it('ne montre rien sans permission ni sans lien configuré', async () => {
    invitation.mockRejectedValueOnce(new Error('403')).mockResolvedValueOnce({ url: null })
    const refuse = render(SettingsVirage)
    const vide = render(SettingsVirage)
    await waitFor(() => expect(invitation).toHaveBeenCalledTimes(2))
    await Promise.resolve()
    expect(refuse.container.textContent).toBe('')
    expect(vide.container.textContent).toBe('')
  })
})
