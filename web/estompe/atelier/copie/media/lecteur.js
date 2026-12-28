const v = document.querySelector('video'), q = new URLSearchParams(location.search), pilote = q.has('enablejsapi')
const dire = (event, info) => { try { parent.dispatchEvent(new parent.MessageEvent('message', { data: JSON.stringify({ event, info }), origin: 'https://www.youtube-nocookie.com', source: window })) } catch {} }
const etat = () => (v.ended ? 0 : v.paused ? 2 : 1)
const infos = () => dire('infoDelivery', { currentTime: v.currentTime, duration: v.duration || 600, playbackRate: v.playbackRate, playerState: etat() })
const jouer = () => v.play().catch(() => pilote ? dire('onAutoplayBlocked', 0) : (v.controls = true))
const F = {
  playVideo: jouer, pauseVideo: () => v.pause(), seekTo: ([s]) => { v.currentTime = s }, setVolume: ([x]) => { v.volume = x / 100; v.muted = !x }, setPlaybackRate: ([x]) => { v.playbackRate = x },
  loadVideoById: ([o]) => { v.currentTime = o.startSeconds || 0; jouer() }, cueVideoById: ([o]) => { v.currentTime = o.startSeconds || 0; v.pause() },
}
window.postMessage = (d) => { let m; try { m = JSON.parse(d) } catch { return } if (m.event === 'listening') { dire('onReady'); infos(); dire('onStateChange', etat()) } else F[m.func]?.(m.args ?? []) }
for (const e of ['play', 'playing', 'pause', 'ended', 'seeked']) v.addEventListener(e, () => { dire('onStateChange', etat()); infos() })
v.addEventListener('timeupdate', infos)
v.controls = !pilote
Promise.resolve(parent.VIVANT.fichier('film.mp4')).then((u) => { v.src = u; v.addEventListener('loadedmetadata', () => { v.currentTime = +q.get('start') || 0; if (q.get('autoplay') !== '0') jouer() }, { once: true }) })
