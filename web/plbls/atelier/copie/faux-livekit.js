const V = self.VIVANT
const evenements = ['Connected', 'Reconnecting', 'SignalReconnecting', 'SignalConnected', 'Reconnected', 'Disconnected', 'ConnectionStateChanged', 'MediaDevicesError', 'ParticipantConnected', 'ParticipantDisconnected', 'TrackPublished', 'TrackSubscribed', 'TrackUnsubscribed', 'TrackUnpublished', 'TrackMuted', 'TrackUnmuted', 'LocalTrackPublished', 'LocalTrackUnpublished', 'ParticipantAttributesChanged', 'ParticipantPermissionsChanged', 'ConnectionQualityChanged', 'ActiveSpeakersChanged']
export const RoomEvent = Object.fromEntries(evenements.map((e) => [e, e]))
export const DisconnectReason = {}
;['UNKNOWN_REASON', 'CLIENT_INITIATED', 'DUPLICATE_IDENTITY', 'SERVER_SHUTDOWN', 'PARTICIPANT_REMOVED', 'ROOM_DELETED'].forEach((n, i) => { DisconnectReason[(DisconnectReason[n] = i)] = n })
const SOURCES = ['unknown', 'camera', 'microphone', 'screen_share', 'screen_share_audio']
export class Track {
  static Kind = { Audio: 'audio', Video: 'video', Unknown: 'unknown' }
  static Source = { Unknown: 'unknown', Camera: 'camera', Microphone: 'microphone', ScreenShare: 'screen_share', ScreenShareAudio: 'screen_share_audio' }
  static sourceToProto = (s) => SOURCES.indexOf(s)
  attachedElements = []; isMuted = false; sid; source = 'unknown'
  constructor(piste) { this.mediaStreamTrack = piste; this.kind = piste.kind }
  attach(el = document.createElement(this.kind)) {
    if (!this.attachedElements.includes(el)) this.attachedElements.push(el)
    el.muted = true; el.srcObject = new MediaStream([this.mediaStreamTrack]); void el.play().catch(() => {})
    return el
  }
  detach(el) { const l = el ? [el] : this.attachedElements; for (const e of l) e.srcObject = null; this.attachedElements = el ? this.attachedElements.filter((e) => e !== el) : []; return l }
  stop() { this.mediaStreamTrack.stop() }
  async mute() { this.couper(true) }
  async unmute() { this.couper(false) }
  couper(m) { if (this.isMuted === m) return; this.isMuted = m; this.mediaStreamTrack.enabled = !m; this.change?.(m) }
  async setProcessor(p) { this.processor = p }
  async stopProcessor() { this.processor = undefined }
  getProcessor() { return this.processor }
  async setDegradationPreference() {}
  async getSenderStats() { return [] }
  async restartTrack() {}
}
export class LocalVideoTrack extends Track {}
export class LocalAudioTrack extends Track {}
export const getLogger = () => new Proxy({}, { get: () => () => {} })
let n = 0
class Publication {
  isDesired = false; track
  constructor(salle, qui, source, faire) { Object.assign(this, { salle, qui, source, faire, trackSid: 'TR_' + ++n, kind: source.includes('audio') || source === 'microphone' ? 'audio' : 'video' }) }
  get isMuted() { return !!this.track?.isMuted }
  get isSubscribed() { return !!this.track }
  get videoTrack() { return this.kind === 'video' ? this.track : undefined }
  get audioTrack() { return this.kind === 'audio' ? this.track : undefined }
  poser(t) { t.sid = this.trackSid; t.source = this.source; t.change = (m) => this.salle.emettre(m ? 'TrackMuted' : 'TrackUnmuted', this, this.qui); this.track = t }
  setSubscribed(on) {
    this.isDesired = on
    if (on && !this.track) { this.poser(new Track(this.faire())); if (this.qui.attributes.muted && this.source === 'microphone') this.track.mediaStreamTrack.enabled = false; queueMicrotask(() => this.track && this.salle.emettre('TrackSubscribed', this.track, this, this.qui)) }
    else if (!on && this.track) { const t = this.track; this.track = undefined; this.salle.emettre('TrackUnsubscribed', t, this, this.qui); t.stop() }
  }
}
class Participant {
  attributes = {}; trackPublications = new Map(); connectionQuality = 'excellent'; permissions = { canPublishSources: [1, 2, 3, 4] }
  constructor(salle, identity, name) { Object.assign(this, { salle, identity, name, isLocal: identity === V.MOI }) }
  get videoTrackPublications() { return new Map([...this.trackPublications].filter(([, p]) => p.kind === 'video')) }
  get audioTrackPublications() { return new Map([...this.trackPublications].filter(([, p]) => p.kind === 'audio')) }
  getTrackPublication(s) { return [...this.trackPublications.values()].find((p) => p.source === s) }
  get isCameraEnabled() { const p = this.getTrackPublication('camera'); return !!p && !p.isMuted }
  get isMicrophoneEnabled() { const p = this.getTrackPublication('microphone'); return !!p && !p.isMuted }
  get isScreenShareEnabled() { return !!this.getTrackPublication('screen_share') }
  setVolume() {}
  offrir(source, faire) { const p = new Publication(this.salle, this, source, faire); this.trackPublications.set(p.trackSid, p); return p }
  async setAttributes(a) { Object.assign(this.attributes, a); this.salle.emettre('ParticipantAttributesChanged', a, this) }
  async publishTrack(t, o = {}) {
    const p = this.offrir(o.source ?? t.source, null); p.poser(t); p.isDesired = true
    this.salle.emettre('LocalTrackPublished', p, this)
    const s = { camera: 'camera', screen_share: 'screen' }[p.source]
    if (s) { V.partager(this.salle.name, s, true); setTimeout(() => this.salle.regarder(p.trackSid), 1500) }
    return p
  }
  async unpublishTrack(t) {
    const p = [...this.trackPublications.values()].find((x) => x.track === t || x.track?.mediaStreamTrack === t); if (!p) return
    this.trackPublications.delete(p.trackSid); p.track.stop(); this.salle.emettre('LocalTrackUnpublished', p, this)
    const s = { camera: 'camera', screen_share: 'screen' }[p.source]; if (s) V.partager(this.salle.name, s, false)
    return p
  }
  async mettre(source, on, C, faire) { const p = this.getTrackPublication(source); if (on && !p) return this.publishTrack(new C(await faire()), { source }); if (on) await p.track.unmute(); else if (p) await this.unpublishTrack(p.track) }
  setMicrophoneEnabled(on) { return this.mettre('microphone', on, LocalAudioTrack, async () => V.voix(0.12)) }
  setCameraEnabled(on) { return this.mettre('camera', on, LocalVideoTrack, async () => V.image(V.MOI, false)) }
  async setScreenShareEnabled(on) { if (on) return this.mettre('screen_share', on, LocalVideoTrack, async () => V.image(V.MOI, true)); const a = this.getTrackPublication('screen_share_audio'); if (a) await this.unpublishTrack(a.track); return this.mettre('screen_share', on) }
}
export class Room {
  state = 'disconnected'; remoteParticipants = new Map(); ecoute = {}; name = ''
  constructor() { this.localParticipant = new Participant(this, V.MOI, 'Camille') }
  on(e, f) { (this.ecoute[e] ??= []).push(f); return this }
  off(e, f) { this.ecoute[e] = (this.ecoute[e] ?? []).filter((x) => x !== f); return this }
  emettre(e, ...a) { for (const f of this.ecoute[e] ?? []) f(...a) }
  async connect(_url, salon) {
    this.name = salon; await new Promise((r) => setTimeout(r, 450))
    for (const f of V.entrer(salon, this)) this.ajouter(f)
    this.state = 'connected'; this.emettre('SignalConnected'); this.emettre('ConnectionStateChanged', 'connected')
  }
  ajouter(f) {
    const p = new Participant(this, f.id, f.nom); p.attributes = { muted: f.muet ? '1' : '' }
    p.offrir('microphone', () => V.voix()); if (f.camera) p.offrir('camera', () => V.image(f.id, false)); if (f.ecran) p.offrir('screen_share', () => V.image(f.id, true))
    this.remoteParticipants.set(f.id, p); return p
  }
  arriver(f) { this.emettre('ParticipantConnected', this.ajouter(f)) }
  partir(id) { const p = this.remoteParticipants.get(id); if (!p) return; this.remoteParticipants.delete(id); p.trackPublications.forEach((x) => x.setSubscribed(false)); this.emettre('ParticipantDisconnected', p) }
  couper(id, on) { const p = this.remoteParticipants.get(id), t = p?.getTrackPublication('microphone')?.track; if (t) t.mediaStreamTrack.enabled = !on }
  regarder(sid) { let i = 0; for (const p of this.remoteParticipants.values()) setTimeout(() => p.setAttributes({ watching: [p.attributes.watching, sid].filter(Boolean).join(',') }), i++ * 600) }
  fermer(raison) {
    if (this.state === 'disconnected') return
    this.state = 'disconnected'; this.remoteParticipants.forEach((p) => p.trackPublications.forEach((x) => { x.track?.stop(); x.track?.detach().forEach((e) => e.localName === 'audio' && e.remove()) })); this.localParticipant.trackPublications.forEach((x) => x.track?.stop())
    V.sortir(this.name); this.emettre('ConnectionStateChanged', 'disconnected'); this.emettre('Disconnected', DisconnectReason[raison])
  }
  async disconnect() { this.fermer('CLIENT_INITIATED') }
  exclure() { this.fermer('PARTICIPANT_REMOVED') }
  async switchActiveDevice() { return true }
}
