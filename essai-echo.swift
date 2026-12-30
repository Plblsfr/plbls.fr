import AppKit
import ScreenCaptureKit
import WebKit
import CoreAudio

final class Mesure: NSObject, SCStreamOutput {
  var max: Float = 0, morceaux = 0
  func stream(_ s: SCStream, didOutputSampleBuffer b: CMSampleBuffer, of t: SCStreamOutputType) {
    guard t == .audio else { return }
    morceaux += 1
    try? b.withAudioBufferList { l, _ in
      for t in l { for v in UnsafeBufferPointer<Float>(t) { self.max = Swift.max(self.max, abs(v)) } }
    }
  }
}

func mesurer(_ exclure: Bool, _ appExclue: Bool) async throws -> Mesure {
  let c = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: false)
  let conf = SCStreamConfiguration()
  conf.capturesAudio = true
  conf.excludesCurrentProcessAudio = exclure
  let m = Mesure()
  let moi = c.applications.filter { $0.processID == getpid() }
  let miennes = c.windows.filter { $0.owningApplication?.processID == getpid() }
  if appExclue { print("moi", moi.map { "\($0.bundleIdentifier) \($0.processID)" }, "fenêtres", miennes.count) }
  let filtre = appExclue ? SCContentFilter(display: c.displays[0], excludingApplications: moi, exceptingWindows: []) : SCContentFilter(display: c.displays[0], excludingWindows: [])
  let s = SCStream(filter: filtre, configuration: conf, delegate: nil)
  try s.addStreamOutput(m, type: .audio, sampleHandlerQueue: .global())
  try await s.startCapture()
  try await Task.sleep(nanoseconds: 4_000_000_000)
  try await s.stopCapture()
  return m
}

let responsable: (pid_t) -> pid_t = unsafeBitCast(dlsym(UnsafeMutableRawPointer(bitPattern: -2), "responsibility_get_pid_responsible_for_pid"), to: (@convention(c) (pid_t) -> pid_t).self)

func lire<T>(_ o: AudioObjectID, _ s: AudioObjectPropertySelector, _ v: T) -> T {
  var a = AudioObjectPropertyAddress(mSelector: s, mScope: kAudioObjectPropertyScopeGlobal, mElement: 0), v = v, n = UInt32(MemoryLayout<T>.size)
  let r = AudioObjectGetPropertyData(o, &a, 0, nil, &n, &v)
  if r != 0 { print("lecture", s, r) }
  return v
}
func processus() -> [AudioObjectID] {
  var a = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyProcessObjectList, mScope: kAudioObjectPropertyScopeGlobal, mElement: 0), n: UInt32 = 0
  AudioObjectGetPropertyDataSize(1, &a, 0, nil, &n)
  var l = [AudioObjectID](repeating: 0, count: Int(n) / 4)
  AudioObjectGetPropertyData(1, &a, 0, nil, &n, &l)
  return l
}
func pid(_ o: AudioObjectID) -> pid_t { lire(o, kAudioProcessPropertyPID, pid_t(0)) }

func capter(_ d: CATapDescription, _ nom: String) async {
  d.isPrivate = true
  var tap = AudioObjectID(0), agg = AudioObjectID(0), proc: AudioDeviceIOProcID?
  let r1 = AudioHardwareCreateProcessTap(d, &tap)
  let f = lire(tap, kAudioTapPropertyFormat, AudioStreamBasicDescription())
  let conf: [String: Any] = [kAudioAggregateDeviceNameKey: "essai", kAudioAggregateDeviceUIDKey: UUID().uuidString, kAudioAggregateDeviceIsPrivateKey: true,
    kAudioAggregateDeviceTapListKey: [[kAudioSubTapUIDKey: d.uuid.uuidString, kAudioSubTapDriftCompensationKey: true]]]
  let r2 = AudioHardwareCreateAggregateDevice(conf as CFDictionary, &agg)
  var a = AudioObjectPropertyAddress(mSelector: kAudioDevicePropertyNominalSampleRate, mScope: kAudioObjectPropertyScopeGlobal, mElement: 0), v = 48000.0
  let r3 = AudioObjectSetPropertyData(agg, &a, 0, nil, 8, &v)
  var niveau: Float = 0, trames = 0, tampons = 0
  let r4 = AudioDeviceCreateIOProcIDWithBlock(&proc, agg, nil) { _, entree, _, _, _ in
    let l = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: entree))
    tampons = l.count
    trames += Int(l[0].mDataByteSize) / 4 / Int(l[0].mNumberChannels)
    for t in l { for v in UnsafeBufferPointer<Float>(t) { niveau = max(niveau, abs(v)) } }
  }
  let r5 = AudioDeviceStart(agg, proc)
  try? await Task.sleep(nanoseconds: 3_000_000_000)
  print("tap \(nom) : codes \(r1) \(r2) \(r3) \(r4) \(r5), format \(f.mSampleRate) \(f.mChannelsPerFrame) canaux drapeaux \(f.mFormatFlags), rythme \(lire(agg, kAudioDevicePropertyNominalSampleRate, 0.0)), \(trames) trames, \(tampons) tampons, niveau \(niveau)")
  AudioDeviceStop(agg, proc); AudioHardwareDestroyAggregateDevice(agg); AudioHardwareDestroyProcessTap(tap)
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let conf = WKWebViewConfiguration()
conf.mediaTypesRequiringUserActionForPlayback = []
let vue = WKWebView(frame: NSRect(x: 0, y: 0, width: 400, height: 300), configuration: conf)
let fenetre = NSWindow(contentRect: vue.frame, styleMask: [.titled], backing: .buffered, defer: false)
fenetre.contentView = vue
fenetre.makeKeyAndOrderFront(nil)
let page = """
<body><script>
const f = 48000, n = f * 2, o = new DataView(new ArrayBuffer(44 + n * 2)), t = (p, s) => [...s].forEach((c, i) => o.setUint8(p + i, c.charCodeAt(0)))
t(0, 'RIFF'); o.setUint32(4, 36 + n * 2, true); t(8, 'WAVEfmt '); o.setUint32(16, 16, true); o.setUint16(20, 1, true); o.setUint16(22, 1, true)
o.setUint32(24, f, true); o.setUint32(28, f * 2, true); o.setUint16(32, 2, true); o.setUint16(34, 16, true); t(36, 'data'); o.setUint32(40, n * 2, true)
for (let i = 0; i < n; i++) o.setInt16(44 + i * 2, Math.sin(i * 440 * 2 * Math.PI / f) * 16000, true)
const a = new Audio(URL.createObjectURL(new Blob([o], { type: 'audio/wav' }))); a.loop = true
a.play().then(() => document.title = 'joue', (e) => document.title = String(e))
</script>
"""
vue.loadHTMLString(page, baseURL: URL(string: "https://exemple.fr"))
Task {
  do {
    try await Task.sleep(nanoseconds: 5_000_000_000)
    print("page :", await vue.title ?? "?")
    let c = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: false)
    print("apps :", c.applications.map { "\($0.bundleIdentifier) \($0.processID)" })
    let liste = processus()
    for o in liste { print("taps processus", o, pid(o), responsable(pid(o)), lire(o, kAudioProcessPropertyBundleID, "" as CFString), lire(o, kAudioProcessPropertyIsRunningOutput, UInt32(0))) }
    print("taps moi", getpid(), responsable(getpid()))
    let miens = liste.filter { responsable(pid($0)) == responsable(getpid()) }
    await capter(CATapDescription(stereoGlobalTapButExcludeProcesses: []), "tout")
    await capter(CATapDescription(stereoGlobalTapButExcludeProcesses: miens), "sauf moi")
    await capter(CATapDescription(stereoMixdownOfProcesses: miens), "moi seul")
    for (exclure, appExclue) in [(true, true)] {
      let m = try await mesurer(exclure, appExclue)
      print("exclure \(exclure), app exclue \(appExclue) : \(m.morceaux) morceaux, niveau \(m.max)")
    }
    exit(0)
  } catch { print("échec :", error); exit(1) }
}
app.run()
