import { fireEvent, render } from '@testing-library/svelte'
import { createRawSnippet } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import Lecteur from './Lecteur.svelte'
import { IDLE_MS } from '../lib/lecteur'

const media = createRawSnippet(() => ({ render: () => '<div class="essai-media"></div>' }))

function monter(props: Record<string, unknown> = {}) {
  const ontoggle = vi.fn()
  const onseek = vi.fn()
  const onson = vi.fn()
  const onsaut = vi.fn()
  const vue = render(Lecteur, { lecture: false, position: 30, duree: 100, ontoggle, onseek, onson, onsaut, children: media, ...props })
  const racine = vue.container.querySelector('.lecteur') as HTMLElement
  return { vue, racine, ontoggle, onseek, onson, onsaut }
}

describe('Lecteur : raccourcis', () => {
  afterEach(() => vi.restoreAllMocks())

  it('sans raccourci global, ne répond qu’au clavier dans le lecteur', async () => {
    const { racine, ontoggle, onseek } = monter()
    await fireEvent.keyDown(document.body, { key: 'k' })
    expect(ontoggle).not.toHaveBeenCalled()
    await fireEvent.keyDown(racine.querySelector('.essai-media')!, { key: 'k' })
    expect(ontoggle).toHaveBeenCalledTimes(1)
    await fireEvent.keyDown(racine.querySelector('.essai-media')!, { key: 'ArrowRight' })
    expect(onseek).toHaveBeenLastCalledWith(40)
  })

  it('les raccourcis globaux répondent depuis la page, et « Passer » seulement quand c’est possible', async () => {
    const { ontoggle, onsaut, vue } = monter({ globaux: ['skip'] })
    await fireEvent.keyDown(document.body, { key: 's' })
    expect(onsaut).not.toHaveBeenCalled()
    await vue.rerender({ sautable: true })
    await fireEvent.keyDown(document.body, { key: 's' })
    expect(onsaut).toHaveBeenCalledTimes(1)
    await fireEvent.keyDown(document.body, { key: 'k' })
    expect(ontoggle).not.toHaveBeenCalled()
  })

  it('sans le droit de piloter, la lecture et la position sont figées mais le son reste réglable', async () => {
    const { racine, vue, ontoggle, onseek, onson } = monter({ pilotable: false })
    expect((vue.getAllByLabelText('Lecture').find((b) => b.classList.contains('lecteur-btn')) as HTMLButtonElement).disabled).toBe(true)
    expect((vue.getByLabelText('Position dans la vidéo') as HTMLInputElement).disabled).toBe(true)
    expect(vue.container.querySelector('.lecteur-grand')).toBeNull()
    const cible = racine.querySelector('.essai-media')!
    await fireEvent.keyDown(cible, { key: 'k' })
    await fireEvent.keyDown(cible, { key: 'ArrowLeft' })
    expect(ontoggle).not.toHaveBeenCalled()
    expect(onseek).not.toHaveBeenCalled()
    await fireEvent.keyDown(cible, { key: 'ArrowDown' })
    expect(onson).toHaveBeenLastCalledWith(95, false)
  })
})

describe('Lecteur : plein écran et sauts', () => {
  afterEach(() => { Reflect.deleteProperty(Element.prototype, 'requestFullscreen'); Reflect.deleteProperty(HTMLVideoElement.prototype, 'webkitEnterFullscreen') })

  it('sur iPhone, met la vidéo elle-même en plein écran', async () => {
    const entrer = vi.fn()
    Object.defineProperty(HTMLVideoElement.prototype, 'webkitEnterFullscreen', { configurable: true, value: entrer })
    const { vue } = monter({ children: createRawSnippet(() => ({ render: () => '<video></video>' })) })
    await fireEvent.click(vue.getByLabelText('Plein écran'))
    expect(entrer).toHaveBeenCalledTimes(1)
    expect(entrer.mock.contexts[0]).toBe(vue.container.querySelector('video'))
  })

  it('cache le bouton quand l’appareil n’a aucun plein écran', () => {
    expect(monter().vue.queryByLabelText('Plein écran')).toBeNull()
  })

  it('avance et recule du même pas avec les boutons et le clavier', async () => {
    const { vue, onseek, racine } = monter({ sauts: true })
    await fireEvent.click(vue.getByLabelText('Avancer de 10 secondes'))
    expect(onseek).toHaveBeenLastCalledWith(40)
    await fireEvent.keyDown(racine.querySelector('.essai-media')!, { key: 'ArrowRight' })
    expect(onseek).toHaveBeenLastCalledWith(40)
    await fireEvent.click(vue.getByLabelText('Reculer de 10 secondes'))
    expect(onseek).toHaveBeenLastCalledWith(20)
  })
})

describe('Lecteur : options', () => {
  afterEach(() => { Reflect.deleteProperty(Element.prototype, 'requestFullscreen') })

  it('sans commandes (direct), ni barre ni bouton central', () => {
    const { vue } = monter({ commandes: false })
    expect(vue.container.querySelector('.lecteur-barre')).toBeNull()
    expect(vue.container.querySelector('.lecteur-grand')).toBeNull()
  })

  it('les sauts, la durée en avance et le plein écran ne s’affichent que demandés', async () => {
    Object.defineProperty(Element.prototype, 'requestFullscreen', { configurable: true, value: vi.fn() })
    const { vue } = monter({ pleinEcran: false, tampon: [[0, 75]] })
    expect(vue.queryByLabelText('Reculer de 10 secondes')).toBeNull()
    expect(vue.queryByLabelText('Plein écran')).toBeNull()
    expect(vue.container.querySelector('.lecteur-avance')).toBeNull()
    await vue.rerender({ sauts: true, avance: true, pleinEcran: true })
    expect(vue.getByLabelText('Reculer de 10 secondes')).toBeTruthy()
    expect(vue.getByLabelText('Plein écran')).toBeTruthy()
    expect(vue.container.querySelector('.lecteur-avance')!.textContent).toContain('0:45')
  })

  it('la barre compacte place la position après le temps, sur une ligne', () => {
    const { vue } = monter({ compact: true })
    const enfants = [...vue.container.querySelector('.lecteur-barre')!.children]
    const rang = (c: string) => enfants.findIndex((e) => e.classList.contains(c))
    expect(rang('lecteur-position')).toBeGreaterThan(rang('lecteur-temps'))
  })
})

describe('Lecteur : premier toucher', () => {
  afterEach(() => vi.useRealTimers())
  const toucher = async (cible: Element, pointerType: string) => {
    await fireEvent(cible, new PointerEvent('pointerdown', { bubbles: true, pointerType }))
    await fireEvent.click(cible)
  }

  it('au doigt, réveille les commandes endormies sans rien actionner', async () => {
    vi.useFakeTimers()
    const { racine, vue } = monter({ lecture: true })
    const surMedia = vi.fn()
    const media = racine.querySelector('.essai-media')!
    media.addEventListener('click', surMedia)
    await vi.advanceTimersByTimeAsync(IDLE_MS + 10)
    expect(racine.classList.contains('idle')).toBe(true)
    await toucher(media, 'touch')
    expect(racine.classList.contains('idle')).toBe(false)
    expect(surMedia).not.toHaveBeenCalled()
    await toucher(media, 'touch')
    expect(surMedia).toHaveBeenCalledTimes(1)
    vue.unmount()
  })

  it('laisse agir du premier coup un bouton resté visible et la souris', async () => {
    vi.useFakeTimers()
    const passer = vi.fn()
    const { racine, vue } = monter({ lecture: true, calques: createRawSnippet(() => ({ render: () => '<button class="lecteur-saut">Passer</button>' })) })
    racine.querySelector('.lecteur-saut')!.addEventListener('click', passer)
    await vi.advanceTimersByTimeAsync(IDLE_MS + 10)
    await toucher(racine.querySelector('.lecteur-saut')!, 'touch')
    expect(passer).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(IDLE_MS + 10)
    racine.querySelector('.essai-media')!.addEventListener('click', passer)
    await toucher(racine.querySelector('.essai-media')!, 'mouse')
    expect(passer).toHaveBeenCalledTimes(2)
    vue.unmount()
  })
})
