import { fireEvent, render, screen } from '@testing-library/svelte'
import { createRawSnippet, tick } from 'svelte'
import { describe, expect, it, vi } from 'vitest'
import { saisir } from '../lib/confirm.svelte'
import { graduations } from '../lib/courbes'
import { ctxmenu } from '../lib/ctxmenu.svelte'
import { fermerDerniere } from '../lib/retour'
import Alerte from './Alerte.svelte'
import Annonce from './Annonce.svelte'
import BarreActions from './BarreActions.svelte'
import Bouton from './Bouton.svelte'
import BoutonFichier from './BoutonFichier.svelte'
import BoutonIcone from './BoutonIcone.svelte'
import ChampRecherche from './ChampRecherche.svelte'
import ChoixPersonne from './ChoixPersonne.svelte'
import ConfirmModal from './ConfirmModal.svelte'
import ContextMenu from './ContextMenu.svelte'
import Courbes from './Courbes.svelte'
import MiniCourbe from './MiniCourbe.svelte'
import EntetePage from './EntetePage.svelte'
import EtatVide from './EtatVide.svelte'
import Etiquette from './Etiquette.svelte'
import Interrupteur from './Interrupteur.svelte'
import Progression from './Progression.svelte'
import Puce from './Puce.svelte'
import PanneauReglages from './PanneauReglages.svelte'
import Segments from './Segments.svelte'
import Squelette from './Squelette.svelte'

const texte = (t: string) => createRawSnippet(() => ({ render: () => `<span>${t}</span>` }))

describe('Bouton', () => {
  it('pose les classes du kit selon la variante', () => {
    render(Bouton, { variante: 'contour', compact: true, danger: true, children: texte('Supprimer') })
    const b = screen.getByRole('button', { name: 'Supprimer' })
    expect(b).toHaveClass('plbls-button', 'plbls-button--contour', 'plbls-button--compact', 'plbls-button--danger')
    expect(b).toHaveAttribute('type', 'button')
  })

  it('se désactive et annonce son travail quand il est occupé', () => {
    render(Bouton, { occupe: true, children: texte('Envoyer') })
    const b = screen.getByRole('button', { name: 'Envoyer' })
    expect(b).toBeDisabled()
    expect(b).toHaveClass('is-busy')
    expect(b).toHaveAttribute('aria-busy', 'true')
  })
})

describe('BoutonFichier', () => {
  it('ouvre le choix de fichier, rend les fichiers et accepte deux fois le même', async () => {
    const onfichiers = vi.fn()
    const { container } = render(BoutonFichier, { onfichiers, accept: 'image/*', children: texte('Changer la photo') })
    const champ = container.querySelector<HTMLInputElement>('input[type=file]')!
    const ouvre = vi.spyOn(champ, 'click')
    await fireEvent.click(screen.getByRole('button', { name: 'Changer la photo' }))
    expect(ouvre).toHaveBeenCalledOnce()
    expect(champ).toHaveAttribute('accept', 'image/*')
    const photo = new File(['x'], 'photo.png', { type: 'image/png' })
    Object.defineProperty(champ, 'files', { value: [photo], configurable: true })
    await fireEvent.change(champ)
    expect(onfichiers).toHaveBeenCalledWith([photo])
    Object.defineProperty(champ, 'files', { value: [], configurable: true })
    await fireEvent.change(champ)
    expect(onfichiers).toHaveBeenCalledOnce()
  })

  it('devient un bouton à icône nommé quand il n’a pas de texte', () => {
    render(BoutonFichier, { onfichiers: () => {}, label: 'Joindre des fichiers', disabled: true })
    const b = screen.getByRole('button', { name: 'Joindre des fichiers' })
    expect(b).toHaveClass('v-ib')
    expect(b).toBeDisabled()
  })
})

describe('Annonce', () => {
  it('ouvre par son texte et s’écarte par sa croix', async () => {
    const onclick = vi.fn()
    const onecarter = vi.fn()
    render(Annonce, { icone: 'etincelle', onclick, onecarter, children: texte('Nouveautés : la recherche') })
    await fireEvent.click(screen.getByRole('button', { name: 'Nouveautés : la recherche' }))
    expect(onclick).toHaveBeenCalledOnce()
    expect(onecarter).not.toHaveBeenCalled()
    await fireEvent.click(screen.getByRole('button', { name: 'Écarter cette annonce' }))
    expect(onecarter).toHaveBeenCalledOnce()
  })
  it('sans geste, reste un simple texte', () => {
    render(Annonce, { icone: 'telecharge', children: texte('Installation…') })
    expect(screen.getByRole('status')).toHaveTextContent('Installation…')
    expect(screen.queryByRole('button')).toBeNull()
  })
})

describe('BarreActions', () => {
  it('annonce ce qui attend et s’assombrit seulement quand elle est active', async () => {
    const { container, rerender } = render(BarreActions, { message: '2 modifications', children: texte('Enregistrer') })
    const barre = container.querySelector('.v-barre-carte')!
    expect(barre).toHaveClass('active')
    expect(barre.querySelector('[aria-live]')).toHaveTextContent('2 modifications')
    await rerender({ active: false, message: '' })
    expect(barre).not.toHaveClass('active')
  })
})

describe('BoutonIcone', () => {
  it('nomme le bouton et ajoute le raccourci à l\'infobulle', async () => {
    const onclick = vi.fn()
    render(BoutonIcone, { icone: 'x', label: 'Fermer', raccourci: 'Échap', onclick })
    const b = screen.getByRole('button', { name: 'Fermer' })
    expect(b).toHaveAttribute('title', 'Fermer (Échap)')
    expect(b).toHaveClass('v-ib')
    expect(b).not.toHaveAttribute('aria-pressed')
    await fireEvent.click(b)
    expect(onclick).toHaveBeenCalledOnce()
  })

  it('montre et annonce les messages non lus', async () => {
    const { rerender } = render(BoutonIcone, { icone: 'menu', label: 'Menu', nonLus: 120 })
    expect(screen.getByRole('button', { name: 'Menu, 120 messages non lus' })).toHaveTextContent('99+')
    await rerender({ nonLus: 1 })
    expect(screen.getByRole('button', { name: 'Menu, 1 message non lu' })).toHaveTextContent('1')
    await rerender({ nonLus: 0 })
    expect(screen.getByRole('button', { name: 'Menu' })).toHaveTextContent('')
  })

  it('garde le libellé accessible quand l\'infobulle est plus courte', () => {
    render(BoutonIcone, { icone: 'corbeille', label: 'Supprimer la liste', titre: 'Supprimer' })
    expect(screen.getByRole('button', { name: 'Supprimer la liste' })).toHaveAttribute('title', 'Supprimer')
  })

  it('marque l\'état enfoncé et la taille', () => {
    render(BoutonIcone, { icone: 'gens', label: 'Membres', actif: true, taille: 'sm' })
    const b = screen.getByRole('button', { name: 'Membres' })
    expect(b).toHaveAttribute('aria-pressed', 'true')
    expect(b).toHaveClass('sm')
  })
})

describe('Interrupteur', () => {
  it('rend le dessin plbls-toggle et prévient du nouvel état', async () => {
    const onchange = vi.fn()
    render(Interrupteur, { checked: false, onchange, children: texte('Aperçu des liens') })
    const c = screen.getByRole('checkbox', { name: 'Aperçu des liens' })
    expect(c).toHaveClass('plbls-toggle__input')
    await fireEvent.click(c)
    expect(onchange).toHaveBeenCalledWith(true, c)
  })
})

describe('Segments', () => {
  const options = [{ valeur: 'a', label: 'Tous' }, { valeur: 'b', label: 'Films', compte: 3 }, { valeur: 'c', label: 'Séries', desactive: true }]

  it('en pressions, marque le choix et prévient au clic', async () => {
    const onchange = vi.fn()
    render(Segments, { options, valeur: 'a', label: 'Filtre', onchange })
    expect(screen.getByRole('group', { name: 'Filtre' })).toHaveClass('v-seg')
    expect(screen.getByRole('button', { name: 'Tous' })).toHaveAttribute('aria-pressed', 'true')
    await fireEvent.click(screen.getByRole('button', { name: /Films/ }))
    expect(onchange).toHaveBeenCalledWith('b')
    expect(screen.getByRole('button', { name: /Films/ })).toHaveAttribute('aria-pressed', 'true')
  })

  it('en onglets, se parcourt aux flèches en sautant les options désactivées', async () => {
    const onchange = vi.fn()
    render(Segments, { options, valeur: 'b', label: 'Rubriques', mode: 'onglets', onchange })
    const liste = screen.getByRole('tablist', { name: 'Rubriques' })
    expect(screen.getByRole('tab', { name: /Films/ })).toHaveAttribute('aria-selected', 'true')
    expect(screen.getByRole('tab', { name: 'Tous' })).toHaveAttribute('tabindex', '-1')
    await fireEvent.keyDown(liste, { key: 'ArrowRight' })
    expect(onchange).toHaveBeenLastCalledWith('a')
    expect(document.activeElement).toBe(screen.getByRole('tab', { name: 'Tous' }))
  })

  it('en liens, marque la page courante', () => {
    render(Segments, { options: [{ valeur: 'x', label: 'Un', href: '#/un' }, { valeur: 'y', label: 'Deux', href: '#/deux' }], valeur: 'y', label: 'Admin', mode: 'liens', apparence: 'onglets' })
    expect(screen.getByRole('link', { name: 'Deux' })).toHaveAttribute('aria-current', 'page')
    expect(screen.getByRole('navigation', { name: 'Admin' })).toHaveClass('v-tabs')
  })

  it('en puces, rend des v-chip', () => {
    render(Segments, { options, valeur: 'a', label: 'Type', apparence: 'puces' })
    expect(screen.getByRole('button', { name: 'Tous' })).toHaveClass('v-chip')
  })
})

describe('EtatVide', () => {
  it('affiche icône, titre, texte et action', () => {
    const { container } = render(EtatVide, { icone: 'film', titre: 'Rien ici', texte: 'Aucun film.', action: texte('Ajouter') })
    expect(container.querySelector('.v-empty svg')).not.toBeNull()
    expect(screen.getByRole('heading', { name: 'Rien ici' })).toBeInTheDocument()
    expect(screen.getByText('Aucun film.')).toHaveClass('v-note')
    expect(screen.getByText('Ajouter')).toBeInTheDocument()
  })

  it('se réduit à une note en mode discret', () => {
    const { container } = render(EtatVide, { texte: 'Aucune conversation.', discret: true })
    expect(container.querySelector('.v-empty')).toBeNull()
    expect(screen.getByText('Aucune conversation.')).toHaveClass('v-note')
  })
})

describe('Alerte', () => {
  it('une erreur est une alerte, avec son icône', () => {
    const { container } = render(Alerte, { ton: 'danger', children: texte('Échec') })
    expect(screen.getByRole('alert')).toHaveClass('v-alert', 'dgr')
    expect(container.querySelector('svg')).not.toBeNull()
  })

  it('une information est un statut, l\'icône peut être retirée', () => {
    const { container } = render(Alerte, { ton: 'ok', icone: false, titre: 'Fait', children: texte('Enregistré') })
    expect(screen.getByRole('status')).toHaveClass('ok')
    expect(container.querySelector('svg')).toBeNull()
    expect(screen.getByText('Fait')).toBeInTheDocument()
  })
})

describe('ChampRecherche', () => {
  it('attend la fin de la frappe avant de chercher, et s\'efface', async () => {
    vi.useFakeTimers()
    const onrecherche = vi.fn()
    render(ChampRecherche, { label: 'Rechercher un film', delai: 300, onrecherche })
    const champ = screen.getByRole('searchbox', { name: 'Rechercher un film' })
    await fireEvent.input(champ, { target: { value: 'du' } })
    await fireEvent.input(champ, { target: { value: 'dune' } })
    expect(onrecherche).not.toHaveBeenCalled()
    vi.advanceTimersByTime(300)
    expect(onrecherche).toHaveBeenCalledExactlyOnceWith('dune')
    vi.useRealTimers()
    await fireEvent.click(screen.getByRole('button', { name: 'Effacer la recherche' }))
    expect(champ).toHaveValue('')
    expect(document.activeElement).toBe(champ)
  })
})

describe('EntetePage', () => {
  it('montre le titre, le menu, la recherche puis l’action', async () => {
    const onmenu = vi.fn()
    const oninput = vi.fn()
    render(EntetePage, { titre: 'Albums', onmenu, detail: '4 albums', recherche: { label: 'Rechercher', oninput }, action: texte('Nouvel album') })
    expect(screen.getByRole('heading', { level: 1, name: 'Albums' })).toBeInTheDocument()
    await fireEvent.click(screen.getByRole('button', { name: 'Menu' }))
    expect(onmenu).toHaveBeenCalledOnce()
    const champ = screen.getByRole('searchbox', { name: 'Rechercher' })
    expect(champ.compareDocumentPosition(screen.getByText('Nouvel album')) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    await fireEvent.input(champ, { target: { value: 'été' } })
    expect(oninput).toHaveBeenCalledExactlyOnceWith('été')
  })

  it('la loupe ouvre le champ, et Retour le vide et le ferme', async () => {
    const oninput = vi.fn()
    const onfermer = vi.fn()
    const { container, rerender } = render(EntetePage, { titre: 'Notes', recherche: { label: 'Rechercher', oninput, onfermer } })
    await fireEvent.click(screen.getByRole('button', { name: 'Ouvrir la recherche' }))
    const champ = screen.getByRole('searchbox', { name: 'Rechercher' })
    expect(document.activeElement).toBe(champ)
    expect(container.querySelector('.entete--cherche')).not.toBeNull()
    await fireEvent.input(champ, { target: { value: 'crêpes' } })
    expect(fermerDerniere()).toBe(true)
    await tick()
    expect(champ).toHaveValue('')
    expect(oninput).toHaveBeenLastCalledWith('')
    expect(onfermer).toHaveBeenCalledOnce()
    expect(container.querySelector('.entete--cherche')).toBeNull()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Ouvrir la recherche' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Ouvrir la recherche' }))
    await rerender({ titre: 'Corbeille' })
    expect(container.querySelector('.entete--cherche')).toBeNull()
  })

  it('garde le champ ouvert quand la frappe change le titre de la page', async () => {
    const recherche = { label: 'Rechercher' }
    const { container, rerender } = render(EntetePage, { titre: 'Notes', recherche })
    await fireEvent.click(screen.getByRole('button', { name: 'Ouvrir la recherche' }))
    await rerender({ titre: 'Notes', recherche: { ...recherche, valeur: 'crêpes' } })
    await rerender({ titre: 'Recherche', recherche: { ...recherche, valeur: 'crêpes' } })
    expect(container.querySelector('.entete--cherche')).not.toBeNull()
    await rerender({ titre: 'Notes', recherche: { ...recherche, valeur: '' } })
    expect(container.querySelector('.entete--cherche')).toBeNull()
  })

  it('sans champ à elle, la page ouvre une autre recherche', async () => {
    const ouvrir = vi.fn()
    render(EntetePage, { titre: 'Récaps', retour: { label: 'Stats', href: '#/stats' }, recherche: { label: 'Rechercher partout', ouvrir } })
    expect(screen.getByRole('link', { name: 'Stats' })).toHaveAttribute('href', '#/stats')
    for (const name of ['Rechercher partout', 'Ouvrir la recherche']) await fireEvent.click(screen.getByRole('button', { name }))
    expect(ouvrir).toHaveBeenCalledTimes(2)
  })
})

describe('Puce', () => {
  it('se retire avec un bouton nommé', async () => {
    const onretirer = vi.fn()
    render(Puce, { onretirer, labelRetirer: 'Retirer Alice', children: texte('Alice') })
    await fireEvent.click(screen.getByRole('button', { name: 'Retirer Alice' }))
    expect(onretirer).toHaveBeenCalledOnce()
  })

  it('devient un bouton à bascule quand elle est cliquable', () => {
    render(Puce, { actif: true, onclick: () => {}, children: texte('Texte') })
    expect(screen.getByRole('button', { name: 'Texte' })).toHaveAttribute('aria-pressed', 'true')
  })
})

describe('Squelette', () => {
  it('annonce le chargement seulement avec un label', () => {
    const { container } = render(Squelette, { forme: 'ligne', nombre: 3, label: 'Chargement des titres' })
    expect(screen.getByRole('status', { name: 'Chargement des titres' })).toBeInTheDocument()
    expect(container.querySelectorAll('.os-ligne')).toHaveLength(3)
  })

  it('reste décoratif sans label', () => {
    const { container } = render(Squelette, { forme: 'bloc', hauteur: '120px' })
    expect(screen.queryByRole('status')).toBeNull()
    expect(container.querySelector('.squelette')).toHaveAttribute('aria-hidden', 'true')
    expect(container.querySelector('.os-bloc')).toHaveStyle({ height: '120px' })
  })
})

describe('Etiquette et Progression', () => {
  it('traduit le ton de l\'étiquette', () => {
    render(Etiquette, { ton: 'danger', children: texte('Erreur') })
    expect(screen.getByText('Erreur').parentElement).toHaveClass('v-tag', 'dgr')
  })

  it('borne la progression et passe au rouge au seuil', () => {
    const { container } = render(Progression, { valeur: 95, max: 100, label: 'Stockage utilisé', seuilDanger: 0.9 })
    const barre = screen.getByRole('progressbar', { name: 'Stockage utilisé' })
    expect(barre).toHaveAttribute('aria-valuenow', '95')
    expect(barre).toHaveClass('prog-danger')
    expect(container.querySelector('i')).toHaveStyle({ width: '95%' })
  })

  it('reste décorative sans label et n\'annonce pas de valeur quand le total est inconnu', () => {
    const { container } = render(Progression, { indetermine: true })
    expect(screen.queryByRole('progressbar')).toBeNull()
    expect(container.querySelector('.v-prog')).toHaveAttribute('aria-hidden', 'true')
    expect(container.querySelector('.v-prog')).toHaveClass('prog-indetermine')
    expect(container.querySelector('i')).toHaveStyle({ width: '100%' })
  })
})

describe('MiniCourbe', () => {
  it('trace la courbe, le seuil au-dessus, et rien pour une série vide', () => {
    const props = { instants: [0, 60, 600], debut: 0, fin: 600, ecart: 100 }
    const { container } = render(MiniCourbe, { ...props, valeurs: [36, 38, 37], seuil: 45 })
    expect(container.querySelector('path')!.getAttribute('d')!.match(/M/g)).toHaveLength(2)
    expect(container.querySelector('line')).toHaveAttribute('y1', '3')
    const vide = render(MiniCourbe, { ...props, valeurs: [null, null, null] }).container
    expect(vide.querySelector('path')).toHaveAttribute('d', '')
    expect(vide.querySelector('line')).toBeNull()
  })
})

describe('Courbes', () => {
  const props = {
    label: 'Températures', instants: [0, 60, 120, 600], debut: 0, fin: 600, ecart: 100,
    series: [{ nom: 'Pi', valeurs: [40, 45, 50, 52] }, { nom: 'sdb', valeurs: [30, null, 31, 32] }],
    formater: (v: number) => `${v} °C`, dater: (t: number) => `t${t}`,
  }

  it('coupe la ligne sur un trou et sur une valeur absente', () => {
    const { container } = render(Courbes, props)
    const [pi, sdb] = [...container.querySelectorAll('path')].map((p) => p.getAttribute('d')!.match(/M/g)!.length)
    expect([pi, sdb]).toEqual([2, 3])
  })

  it('lit les dernières valeurs, puis celles choisies au clavier', async () => {
    render(Courbes, props)
    const lecteur = screen.getByRole('slider', { name: 'Températures' })
    expect(lecteur).toHaveAttribute('aria-valuetext', 't600 : Pi 52 °C, sdb 32 °C')
    await fireEvent.keyDown(lecteur, { key: 'Home' })
    await fireEvent.keyDown(lecteur, { key: 'ArrowRight' })
    expect(lecteur).toHaveAttribute('aria-valuetext', 't60 : Pi 45 °C, sdb illisible')
  })

  it('gradue sur des valeurs rondes, même pour une série plate ou vide', () => {
    expect(graduations([31, 52])).toEqual([30, 40, 50, 60])
    expect(graduations([44, 44])).toEqual([44, 45])
    expect(graduations([null])).toEqual([0, 1])
    expect(graduations([3.87e12, 3.871e12], 1e10)).toEqual([3.87e12, 3.88e12])
  })
})

describe('ContextMenu', () => {
  it('une entrée « sous » remplace le menu par ses choix, au même endroit', async () => {
    render(ContextMenu)
    const choisir = vi.fn()
    ctxmenu.at = { x: 10, y: 10, items: [{ label: 'Notifications', suite: () => [{ label: 'Rien', checked: false, run: choisir }] }] }
    await tick()
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Notifications' }))
    expect(ctxmenu.at).toMatchObject({ x: 10, y: 10 })
    await fireEvent.click(screen.getByRole('menuitemradio', { name: 'Rien' }))
    expect(choisir).toHaveBeenCalled()
    expect(ctxmenu.at).toBeNull()
  })

  const ouvrir = async () => {
    render(ContextMenu)
    ctxmenu.at = { x: 0, y: 0, items: [{ label: 'Répondre', run: () => {} }] }
    expect(await screen.findByRole('menuitem', { name: 'Répondre' })).toBeInTheDocument()
  }
  const redimensionner = async (largeur: number, hauteur: number) => {
    Object.assign(window, { innerWidth: largeur, innerHeight: hauteur })
    await fireEvent(window, new Event('resize'))
  }

  it('reste ouvert quand seule la hauteur change (clavier virtuel replié)', async () => {
    await redimensionner(400, 500)
    await ouvrir()
    await redimensionner(400, 800)
    expect(screen.getByRole('menuitem', { name: 'Répondre' })).toBeInTheDocument()
    ctxmenu.at = null
  })

  it('reste ouvert quand la page défile sans geste (liste recollée en bas), se ferme au glissé du doigt', async () => {
    await ouvrir()
    await fireEvent.scroll(document.body)
    expect(screen.getByRole('menuitem', { name: 'Répondre' })).toBeInTheDocument()
    await fireEvent(document.body, new Event('touchmove', { bubbles: true }))
    expect(screen.queryByRole('menu')).not.toBeInTheDocument()
  })

  it('se ferme quand la largeur change', async () => {
    await redimensionner(400, 800)
    await ouvrir()
    await redimensionner(800, 400)
    expect(screen.queryByRole('menu')).not.toBeInTheDocument()
  })

  it('ouvre la suite d\'une entrée à la même place, puis lance le choix', async () => {
    const rien = vi.fn()
    render(ContextMenu)
    ctxmenu.at = { x: 12, y: 20, items: [{ label: 'Notifications', suite: () => [{ label: 'Rien', checked: false, run: rien }] }] }
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Notifications' }))
    expect(ctxmenu.at).toMatchObject({ x: 12, y: 20 })
    await fireEvent.click(screen.getByRole('menuitemradio', { name: 'Rien' }))
    expect(rien).toHaveBeenCalledOnce()
    expect(screen.queryByRole('menu')).not.toBeInTheDocument()
  })

  it('devient un panneau du bas à l\'appui long sur un petit écran, avec ses boutons rapides', async () => {
    const reagir = vi.fn()
    await redimensionner(390, 800)
    render(ContextMenu)
    ctxmenu.at = { x: 12, y: 20, tactile: true, items: [{ label: 'Réagir', rapides: [{ label: 'Réagir avec 👍', texte: '👍', run: reagir }] }, { label: 'Répondre', run: () => {} }] }
    expect(await screen.findByRole('menu')).toHaveClass('ctxmenu--bas')
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Réagir avec 👍' }))
    expect(reagir).toHaveBeenCalledOnce()
    ctxmenu.at = { x: 12, y: 20, items: [{ label: 'Répondre', run: () => {} }] }
    expect(await screen.findByRole('menu')).not.toHaveClass('ctxmenu--bas')
    ctxmenu.at = null
  })

  it('règle un curseur sans fermer le menu et affiche la valeur', async () => {
    const vus: number[] = []
    render(ContextMenu)
    ctxmenu.at = { x: 0, y: 0, items: [{ label: 'Volume', curseur: { valeur: 100, min: 0, max: 300, pas: 5, unite: ' %', onchange: (v) => vus.push(v) } }] }
    const curseur = await screen.findByRole('slider', { name: /Volume/ })
    expect(screen.getByText('100 %')).toBeInTheDocument()
    await fireEvent.input(curseur, { target: { value: '150' } })
    expect(vus).toEqual([150])
    expect(screen.getByText('150 %')).toBeInTheDocument()
    expect(screen.getByRole('menu')).toBeInTheDocument()
    ctxmenu.at = null
  })

  it('garde une entrée inactive visible, avec son explication, et la saute au clavier', async () => {
    const lancer = vi.fn()
    render(ContextMenu)
    ctxmenu.at = { x: 0, y: 0, items: [{ label: 'Partager', icone: 'ecran', aide: 'Depuis un ordinateur', inactif: true, run: lancer }, { label: 'Regarder', icone: 'tele', run: () => {} }] }
    const partager = await screen.findByRole('menuitem', { name: /Partager.*Depuis un ordinateur/ })
    expect(partager).toBeDisabled()
    expect(partager.querySelector('svg')).toBeInTheDocument()
    expect(screen.getByRole('menuitem', { name: 'Regarder' })).toHaveFocus()
    partager.click()
    expect(lancer).not.toHaveBeenCalled()
    ctxmenu.at = null
  })
})

describe('PanneauReglages', () => {
  const pages = [{ id: 'compte', label: 'Compte', icone: 'perso' as const }, { id: 'sons', label: 'Sons', icone: 'vol' as const }]
  const monter = () => {
    const gestes = { onchoisir: vi.fn(), onliste: vi.fn(), onfermer: vi.fn() }
    render(PanneauReglages, { titre: 'Paramètres', pages, courante: 'sons', enPage: true, titrePage: 'Sons', children: texte('Volume'), ...gestes })
    return gestes
  }

  it('montre la page courante sous un seul h1 et mène aux autres', async () => {
    const g = monter()
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Sons')
    expect(screen.getByRole('button', { name: 'Sons' })).toHaveAttribute('aria-current', 'page')
    await fireEvent.click(screen.getByRole('button', { name: 'Compte' }))
    expect(g.onchoisir).toHaveBeenCalledWith('compte')
    await fireEvent.click(screen.getByRole('button', { name: /^‹ ?Paramètres$/ }))
    expect(g.onliste).toHaveBeenCalled()
  })

  it('se ferme avec Échap, sauf sous une fenêtre ouverte', async () => {
    const g = monter()
    const fenetre = document.body.appendChild(document.createElement('plbls-modal'))
    await fireEvent.keyDown(window, { key: 'Escape' })
    expect(g.onfermer).not.toHaveBeenCalled()
    fenetre.remove()
    await fireEvent.keyDown(window, { key: 'Escape' })
    expect(g.onfermer).toHaveBeenCalledOnce()
  })
})

describe('ConfirmModal', () => {
  it('reste ouverte avec le texte tapé et la raison quand la saisie est refusée', async () => {
    render(ConfirmModal)
    const reponse = saisir({ titre: 'Renommer', action: 'Renommer', saisie: { label: 'Nom', valeur: 'Ancien', verifier: async (v) => (v === 'Pris' ? 'Ce nom est déjà pris.' : '') } })
    const champ = await screen.findByRole('textbox', { name: 'Nom' })
    await fireEvent.input(champ, { target: { value: 'Pris' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Renommer' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Ce nom est déjà pris.')
    expect(champ).toHaveValue('Pris')
    await fireEvent.input(champ, { target: { value: 'Libre' } })
    expect(screen.queryByRole('alert')).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Renommer' }))
    expect(await reponse).toBe('Libre')
    expect(screen.queryByRole('dialog')).toBeNull()
  })
})

describe('ChoixPersonne', () => {
  const gens = [
    { cle: 'theo', nom: 'Théo Martin', pseudo: 'tmartin' },
    { cle: 'ines', nom: 'Inès', pseudo: 'ines' },
    { cle: 'zoe', nom: 'Zoé (Lyon)', pseudo: 'mzo' },
    { cle: 'c1', nom: '# général', groupe: 'Salons', mots: 'Famille' },
  ]
  const photo = createRawSnippet(() => ({ render: () => '<i></i>' }))
  const noms = () => screen.queryAllByRole('option').map((o) => o.querySelector('b')?.textContent)

  it('propose tout le monde à l\'ouverture et filtre sur le nom et le pseudo, sans accents ni majuscules', async () => {
    render(ChoixPersonne, { label: 'Envoyer à', gens, photo, introuvable: 'Personne de ce nom.' })
    expect(noms()).toEqual(['Théo Martin', 'Inès', 'Zoé (Lyon)', '# général'])
    const champ = screen.getByRole('searchbox', { name: 'Envoyer à' })
    for (const [q, attendu] of [['THEO', ['Théo Martin']], ['martin', ['Théo Martin']], ['tmar', ['Théo Martin']], ['lyon', ['Zoé (Lyon)']], ['mzo', ['Zoé (Lyon)']], ['famille', ['# général']], ['#gen', ['# général']], ['@inès', ['Inès']], ['xyz', []]] as const) {
      await fireEvent.input(champ, { target: { value: q } })
      expect(noms(), q).toEqual(attendu)
    }
    expect(screen.getByRole('status')).toHaveTextContent('Personne de ce nom.')
  })

  it('se pilote au clavier : flèches, Entrée, Échap', async () => {
    const onchoix = vi.fn()
    render(ChoixPersonne, { label: 'Envoyer à', gens, photo, onchoix })
    const champ = screen.getByRole('searchbox')
    await fireEvent.keyDown(champ, { key: 'Enter' })
    expect(onchoix).not.toHaveBeenCalled()
    await fireEvent.keyDown(champ, { key: 'ArrowDown' })
    await fireEvent.keyDown(champ, { key: 'ArrowDown' })
    expect(document.getElementById(champ.getAttribute('aria-activedescendant')!)).toHaveTextContent('Inès')
    await fireEvent.keyDown(champ, { key: 'Enter' })
    expect(onchoix).toHaveBeenLastCalledWith(gens[1])
    expect(screen.getByRole('option', { selected: true })).toHaveTextContent('Inès')
    await fireEvent.input(champ, { target: { value: 'zoe' } })
    await fireEvent.keyDown(champ, { key: 'Enter' })
    expect(onchoix).toHaveBeenLastCalledWith(gens[2])
    await fireEvent.keyDown(champ, { key: 'Escape' })
    expect(champ).toHaveValue('')
  })

  it('oublie le choix que la recherche fait sortir de la liste, et garde celui qu\'on voit encore', async () => {
    render(ChoixPersonne, { label: 'Envoyer à', gens, photo })
    const champ = screen.getByRole('searchbox')
    await fireEvent.click(screen.getByRole('option', { name: /général/ }))
    await fireEvent.input(champ, { target: { value: 'gén' } })
    expect(screen.getByRole('option', { selected: true })).toHaveTextContent('général')
    await fireEvent.input(champ, { target: { value: 'zoe' } })
    expect(screen.queryByRole('option', { selected: true })).toBeNull()
    await fireEvent.input(champ, { target: { value: '' } })
    expect(screen.queryByRole('option', { selected: true })).toBeNull()
  })

  it('choisit plusieurs personnes, et rien pendant qu\'une ligne travaille', async () => {
    const onchoix = vi.fn()
    const { rerender } = render(ChoixPersonne, { label: 'Membres', gens, photo, multiple: true, onchoix })
    await fireEvent.click(screen.getByRole('option', { name: /Théo/ }))
    await fireEvent.click(screen.getByRole('option', { name: /Inès/ }))
    expect(screen.getByText('2 personnes : Théo Martin, Inès')).toBeInTheDocument()
    await fireEvent.click(screen.getByRole('option', { name: /Théo/ }))
    expect(screen.getAllByRole('option', { selected: true })).toHaveLength(1)
    await rerender({ occupe: 'ines' })
    await fireEvent.click(screen.getByRole('option', { name: /Zoé/ }))
    expect(onchoix).toHaveBeenCalledTimes(3)
  })
})
