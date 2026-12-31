/** Ce que chaque plateforme (web, windows, android) fournit au frontend : le frontend n'en teste aucune, il appelle `platform`. */
import type { Component } from 'svelte'
import type { IconName } from '@plbls/ui-svelte'
import type { NetworkDriver } from './reseau'
import type { CastDriver } from '../lecture/films'
import type { Available, Remote } from '../../plbls/src/lib/updater.svelte'
import type { SettingsTab } from './settings.svelte'

export interface UpdateDriver {
  /** Version installée, si elle ne se lit pas dans le build. */
  version?(): Promise<string>
  fetchRemote(): Promise<Remote | null>
  /** Renvoie true si l'app reste ouverte après l'installation (sinon elle est relancée ou rechargée). */
  install(available: Available | null, progress: (p: number) => void): Promise<boolean>
  /** Mise à jour imposée : l'installer d'elle-même (web : rechargement) plutôt que d'attendre un clic. */
  installOnBlock: boolean
  installLabel: string
}

export interface AuthDriver {
  setup(): void
  login(register: boolean): Promise<void>
  diagnose(): Promise<string>
  logout(): Promise<void>
}

export interface LecteurDriver {
  jeton(): Promise<string | null>
  connecter(issuer: string): Promise<void>
  deconnecter(): Promise<void>
}

export interface SortieVocale { id: 'haut-parleur' | 'ecouteur' | 'casque'; active: boolean }
export interface CaptureSource { id: string; kind: 'screen' | 'window'; title: string; app: string; width: number; height: number }

/** Liste des écrans et fenêtres avec miniatures. La source choisie est capturée et publiée par le code natif (`start`), ou désignée au `getDisplayMedia` du moteur web (`designer`). */
export interface CaptureDriver {
  listSources(): Promise<CaptureSource[]>
  /** Miniature sous forme d'URL locale (à libérer avec URL.revokeObjectURL). */
  thumbUrl(id: string): Promise<string>
  designer?(id: string): Promise<void>
  start?(url: string, token: string, id: string, fps: number, height: number, bitrate: number, audio: boolean, motion: boolean, fin: () => void): Promise<string>
  stop?(): Promise<void>
  /** Le code natif n'envoie pas le son. */
  sansSon?: boolean
  /** Liste refusée : ouvre aussitôt la fenêtre de choix du système. */
  repli?: boolean
  /** Précision affichée quand la liste est refusée (autorisation du système). */
  aide?: string
}

export interface PushDriver {
  supported(): boolean
  enabled(): Promise<boolean>
  /** Renvoie false si la permission est refusée ou si le serveur n'a pas le push. */
  enable(): Promise<boolean>
  disable(): Promise<void>
  /** Au démarrage : réenregistre l'abonnement. */
  refresh(): Promise<void>
  /** Le serveur peut répondre 501 (push absent) : le tester à l'ouverture des réglages. */
  probeServer: boolean
  /** Jeton de l'appareil (FCM sur Android), réutilisé par Entracte pour ses propres notifications. */
  token?(): Promise<string>
}

export interface NotificationDriver {
  /** Affiche une notification (`conv` : conversation à marquer lue par le bouton du toast ; `icon` : icône du serveur). */
  show(n: { title: string; body: string; href: string; conv: string; tag: string; icon: string }): Promise<void>
  supported(): boolean
  ask(): Promise<boolean>
  /** Le navigateur ignore la demande de permission sans geste de l'utilisateur. */
  needsGesture(): boolean
  push: PushDriver | null
  listenActions?(markRead: (conv: string) => void): void
  setBadge?(n: number): Promise<void>
  /** Bouton « notification de test » dans les réglages. */
  testable: boolean
  /** Indication affichée dans les réglages (ex. installer l'app sur iPhone). */
  hint?(): string
}

export interface GlobalPttDriver {
  register(code: string, onChange: (on: boolean) => void): Promise<() => Promise<void>>
  check(code: string): Promise<string>
  refus(code: string): string
}

export interface DebugStore {
  set(enabled: boolean): Promise<void>
  read(): Promise<string>
  write(line: string): void
  clear(): Promise<void>
}

/** Espace dédié d'une plateforme (ex. une bibliothèque de l'app) : entrée dans la barre des serveurs, menu latéral et page. */
export interface Space {
  id: string
  title: string
  icon: IconName
  visible(): boolean
  pastille?(): string
  nav: Component
  page: Component<{ section?: string }>
  pages?(): PageEspace[]
  contenus?(): Promise<ContenuEspace[]>
}

export interface PageEspace { label: string; section?: string; mots?: string; reglage?: boolean }
export interface ContenuEspace { id: string; titre: string; detail?: string; mots?: string; ouvrir(): void }

export interface SettingsPage {
  id: string
  label: string
  icon: IconName
  badge?: string
  index: readonly string[]
  visible(): boolean
  page: Component
}

export type TexteDicte = (texte: string, fin: boolean) => void

export interface FluxDictee {
  ajouter(son: ArrayBuffer): void
  terminer(): void
  abandonner(): void
}

export interface DicteeLocale {
  etat(): Promise<{ installe: boolean; taille: number }>
  installer(avancer: (a: { recu: number; total: number | null }) => void): Promise<void>
  annuler(): Promise<void>
  supprimer(): Promise<void>
  ouvrir(recevoir: TexteDicte, perdu: () => void): Promise<FluxDictee>
}

export type SourceEnregistrement = { url: string; nom: string; taille: number | null } | { blob: Blob; nom: string }

export interface OptionsEnregistrement {
  demander: boolean
  dossier: string | null
  progression(recu: number, total: number | null): void
  signal: AbortSignal
}

export type FinEnregistrement = 'termine' | 'annule' | 'confie'

export interface EnregistrementDriver {
  telephone: boolean
  selecteur: boolean
  dossier?: { choisir(): Promise<string | null>; libelle(dossier: string | null): string }
  enregistrer(source: SourceEnregistrement, o: OptionsEnregistrement): Promise<FinEnregistrement>
}

export interface IaDriver {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>
  canal<T>(recevoir: (message: T) => void): Promise<unknown>
  importer?(genre: 'texte' | 'images' | 'loras' | 'videos'): Promise<string | null>
}

export interface PhotosRecues { ouvrir: boolean; fichiers: File[]; refusees: number }

export type OptionsCle = PublicKeyCredentialCreationOptionsJSON & { rp: { id: string } }
export interface CleCreee { id: string; client_data: string; attestation_object: string }

export interface Platform {
  /** Plateforme déclarée au serveur (tableau de bord d'administration). */
  id(): string
  updates: UpdateDriver
  /** Absent : connexion par le gateway (cookie de session). */
  auth?: AuthDriver
  lecteur?: LecteurDriver
  notifications: NotificationDriver
  creerCle?(options: OptionsCle): Promise<CleCreee>
  capture?: CaptureDriver
  globalPtt?: GlobalPttDriver
  debugStore?: DebugStore
  /** Capture de la fenêtre d'Estompe pour un signalement ; `auto` : sans accord préalable de l'utilisateur. */
  screenshot?: { auto: boolean; capture(): Promise<Blob | null> }
  spaces: Space[]
  /** Ce que la plateforme affiche dans les réglages et l'interface. */
  slots: {
    /** Page de connexion : liens de téléchargement des apps. */
    login?: Component
    /** Réglages › Application : mise à jour de l'app. */
    settingsUpdate?: Component
    settingsNotifications?: Component
    settingsVoice?: Component
    settingsPtt?: Component
    settingsShare?: Component
    settingsDebug?: Component
    settingsPages?: SettingsPage[]
    settingsIndex?: Partial<Record<SettingsTab, readonly string[]>>
  }
  /** Barre de fenêtre dessinée par l'app (fenêtre sans décorations système), affichée au-dessus de l'interface. */
  chrome?: Component
  /** Préparation de chaque fenêtre, annexes comprises, avant le montage de l'interface. */
  installer?(): void
  /** Démarrage de l'app principale (overlays, liens, activité…). */
  start(): void
  /** Fenêtres annexes (overlays) : `#hash` → composant ; page légère, sans session. */
  windows: Record<string, Component>
  /** Rouvre la dernière vue au lancement. */
  restoresLastView(): boolean
  /** Le bouton Retour passe par la plateforme (`retour()`), pas par l'historique du navigateur. */
  retourNatif?: boolean
  pauseLecteurCache?: boolean
  /** Ouvre la conversation de la notification qui a lancé l'app. */
  openFromNotification(): boolean
  /** Retire la notification de cette conversation. */
  cancelNotification(conv: string): void
  /** Ctrl+Alt+B ouvre le signalement. */
  reportShortcut: boolean
  /** Ré-encode une vidéo en H.264 (HEVC et AV1 sont souvent illisibles dans un navigateur) ; absent, l'original part tel quel. */
  toH264?(file: Blob): Promise<Blob>
  /** Aide en cas de micro refusé par le système. */
  micHelp: string
  /** Libellé de la plateforme dans les journaux de debug. */
  label(): string
  /** Raccourci du push-to-talk : texte explicatif sous la touche. */
  pttNote: string
  /** Overlay des participants du vocal : interrupteur dans les contrôles vocaux. */
  voiceOverlay?: { available(): boolean; hidden(): boolean; toggle(): void }
  /** Vocal en cours : la plateforme le garde actif en arrière-plan (`channelId` null : plus de vocal). */
  voiceCall?: {
    update(s: { channelId: string | null; muted: boolean; deafened: boolean }): void
    sorties?(): SortieVocale[]
    choisirSortie?(id: SortieVocale['id']): void
  }
  /** Type de connexion (Wi-Fi ou données mobiles), si la plateforme sait le dire. */
  network?: NetworkDriver
  /** Application au premier plan (jeu en cours), si la plateforme sait la détecter. */
  foregroundApp?(): Promise<string | null>
  dictee?: DicteeLocale
  enregistrement?: EnregistrementDriver
  ouvrirFichier?(url: () => Promise<string | null>): Promise<boolean>
  cast?: CastDriver
  ia?: IaDriver
  photosRecues?(recevoir: (photos: PhotosRecues) => void): () => void
}

let current: Platform | null = null

export function setPlatform(p: Platform) { current = p }

/** Faux tant que `main.ts` n'a pas installé la plateforme (les modules chargés par elle ne peuvent pas encore la lire). */
export const platformReady = () => current !== null

/** La plateforme du build ; `main.ts` (ou le test) l'installe avant tout autre module. */
export const platform: Platform = new Proxy({} as Platform, {
  get(_, k) {
    if (!current) throw new Error('plateforme non initialisée (setPlatform)')
    return current[k as keyof Platform]
  },
})

export const reportPlatform = () => { const p = platform.id(); return ['windows', 'macos', 'linux'].includes(p) ? 'desktop' : p }
