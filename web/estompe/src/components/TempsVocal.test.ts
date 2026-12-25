import { render } from '@testing-library/svelte'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { api } from '../lib/api'
import { app } from '../lib/store.svelte'
import type { ServerDetail } from '../lib/types'
import MembersPanel from './MembersPanel.svelte'
import ProfileModal from './ProfileModal.svelte'

const membre = (id: string, pseudo: string) => ({ id, pseudo, online: true, roles: [] })
const detail = { server: { id: 's', name: 'La bande', owner_id: 'moi' }, members: [membre('moi', 'Théo'), membre('max', 'Max')], channels: [], categories: [], roles: [] } as unknown as ServerDetail

beforeEach(() => {
  vi.spyOn(api, 'userBadges').mockResolvedValue([])
  vi.spyOn(api, 'memberHistory').mockResolvedValue([])
  app.meId = 'moi'
  app.details.s = detail
  app.voiceStats.s = { moi: 1200, max: 1140 }
})
afterEach(() => { vi.restoreAllMocks(); delete app.details.s; delete app.voiceStats.s; app.meId = '' })

it('ne montre aucun temps en vocal dans la liste des membres', () => {
  const vue = render(MembersPanel, { detail })
  expect(vue.getByText('Max')).toBeInTheDocument()
  expect(vue.container.textContent).not.toMatch(/\d+\s?min/)
})

it('ne montre le temps en vocal que dans ma propre fiche', () => {
  const autre = render(ProfileModal, { userId: 'max', serverId: 's', onclose: () => {} })
  expect(autre.queryByText('Temps passé en vocal')).toBeNull()
  autre.unmount()
  const moi = render(ProfileModal, { userId: 'moi', serverId: 's', onclose: () => {} })
  expect(moi.getByText('Temps passé en vocal')).toBeInTheDocument()
  expect(moi.getByText('Visible par toi seul.')).toBeInTheDocument()
})
