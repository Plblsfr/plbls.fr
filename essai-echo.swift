import AppKit
import ScreenCaptureKit
import WebKit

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
  let filtre = appExclue ? SCContentFilter(display: c.displays[0], excludingApplications: moi, exceptingWindows: miennes) : SCContentFilter(display: c.displays[0], excludingWindows: [])
  let s = SCStream(filter: filtre, configuration: conf, delegate: nil)
  try s.addStreamOutput(m, type: .audio, sampleHandlerQueue: .global())
  try await s.startCapture()
  try await Task.sleep(nanoseconds: 4_000_000_000)
  try await s.stopCapture()
  return m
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
    for (exclure, appExclue) in [(false, false), (true, false), (false, true), (true, true)] {
      let m = try await mesurer(exclure, appExclue)
      print("exclure \(exclure), app exclue \(appExclue) : \(m.morceaux) morceaux, niveau \(m.max)")
    }
    exit(0)
  } catch { print("échec :", error); exit(1) }
}
app.run()
