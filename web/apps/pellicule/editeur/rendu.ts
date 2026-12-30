import { CADRE_PLEIN, PINCEAUX, REGLAGES, REGLAGES_ZONE, ZONES, couleurFiltre, inverse, matriceSortie, projeter, tableCourbes, tailleTournee, type Matrice, type Note, type Pinceau, type Point, type Retouche, type Trait } from './modele'

export interface Masque { data: Uint8Array; l: number; h: number }

const SOMMET = `#version 300 es
in vec2 p; out vec2 uv; uniform float sens;
void main(){ uv = p; gl_Position = vec4(p.x * 2. - 1., (p.y * 2. - 1.) * sens, 0., 1.); }`

const FLOU = `#version 300 es
precision highp float; in vec2 uv; out vec4 o; uniform sampler2D img; uniform vec2 pas;
void main(){
  vec4 c = texture(img, uv) * .1964825;
  c += (texture(img, uv + pas * 1.4117647) + texture(img, uv - pas * 1.4117647)) * .2969069;
  c += (texture(img, uv + pas * 3.2941176) + texture(img, uv - pas * 3.2941176)) * .0944704;
  c += (texture(img, uv + pas * 5.1764706) + texture(img, uv - pas * 5.1764706)) * .0103814;
  o = c;
}`

const FOND = `#version 300 es
precision highp float; in vec2 uv; out vec4 o; uniform sampler2D img, sujet;
void main(){ float a = 1. - texture(sujet, uv).r; o = vec4(texture(img, uv).rgb * a, a); }`

const FINAL = `#version 300 es
precision highp float; in vec2 uv; out vec4 o;
uniform sampler2D img, doux, fond, ciel, sujet, courbes, m_light, m_color, m_blur, m_sharp;
uniform mat3 versSource, filtre; uniform float decalage, rapport, proportion, l_light, l_color, l_blur, l_sharp;
uniform vec2 px, cadreT;
uniform float ${REGLAGES.map((r) => `u_${r.cle}`).join(', ')};
uniform vec4 ${ZONES.map((z) => `z_${z.cle}`).join(', ')};
const vec3 L = vec3(.2126, .7152, .0722);
float lum(vec3 c){ return dot(c, L); }
vec3 satu(vec3 c, float v){ return mix(vec3(lum(c)), c, 1. + v); }
vec3 expo(vec3 c, float v){ return pow(max(c, 0.), vec3(2.2)) * exp2(v * 2.); }
vec3 gam(vec3 c){ return pow(c, vec3(1. / 2.2)); }
vec3 chaud(vec3 c, float v){ return c * vec3(1. + .22 * v, 1. + .04 * v, 1. - .22 * v); }
vec3 contra(vec3 c, float v){ return (c - .5) * (v > 0. ? 1. + v : 1. + v * .6) + .5; }
float alea(vec2 p){ return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
vec3 zone(vec3 c, vec4 z, float m){
  if (m <= 0. || z == vec4(0.)) return c;
  return mix(c, satu(contra(chaud(gam(expo(c, z.x * .6)), z.w), z.y * .7), z.z), m);
}
void main(){
  vec3 h = versSource * vec3(uv, 1.);
  vec2 s = h.xy / h.z;
  if (s.x < -.002 || s.y < -.002 || s.x > 1.002 || s.y > 1.002) { o = vec4(0., 0., 0., 1.); return; }
  vec3 c = texture(img, s).rgb;
  vec3 d = texture(doux, s).rgb;
  if (u_denoise > 0.) {
    vec3 t = vec3(0.); float n = 0.; float k = 90. - u_denoise * 75.;
    for (int y = -3; y <= 3; y++) for (int x = -3; x <= 3; x++) {
      vec3 v = texture(img, s + vec2(x, y) * px * 1.2).rgb; vec3 e = v - c;
      float w = exp(-dot(e, e) * k - float(x * x + y * y) * .08); t += v * w; n += w;
    }
    c = mix(c, t / n, min(1., u_denoise * 1.6));
  }
  float net = u_sharpness * 1.6 + l_sharp * texture(m_sharp, s).r * 2.;
  if (net != 0.) {
    vec3 v = (texture(img, s + vec2(px.x, 0.)).rgb + texture(img, s - vec2(px.x, 0.)).rgb + texture(img, s + vec2(0., px.y)).rgb + texture(img, s - vec2(0., px.y)).rgb) * .25;
    c += (c - v) * (net > 0. ? net : net * .6);
  }
  c += (c - d) * u_clarity * .7 * (1. - abs(2. * lum(d) - 1.) * .6);
  float sj = texture(sujet, s).r;
  if (u_blur > 0.) { vec4 f = texture(fond, s); c = mix(c, f.rgb / max(f.a, .02), smoothstep(.15, .85, 1. - sj)); }
  c = mix(c, d, clamp(abs(l_blur) * texture(m_blur, s).r, 0., 1.));
  if (u_dehaze != 0.) {
    float v = min(d.r, min(d.g, d.b)) * abs(u_dehaze) * .75;
    c = u_dehaze > 0. ? (c - v * .92) / (1. - v) : mix(c, vec3(.88), abs(u_dehaze) * .35 + v * .2);
  }
  c = clamp(c, 0., 1.);
  c = gam(expo(c, u_exposure + l_light * texture(m_light, s).r));
  c = pow(max(c, 0.), vec3(exp(-u_brightness * .7)));
  float g = max(lum(c), .0005);
  float b = clamp(mix(g, lum(d) * g / max(lum(texture(img, s).rgb), .02), .5), 0., 1.);
  float n = g;
  n += u_highlights * .32 * smoothstep(.4, .95, b) * (u_highlights > 0. ? 1. - g : g);
  n += u_shadows * .5 * (1. - smoothstep(.02, .6, b)) * mix(.3, 1., smoothstep(0., .16, g)) * (u_shadows > 0. ? 1. - g : g);
  n += u_whites * .22 * smoothstep(.55, 1., g) + u_blacks * .2 * (1. - smoothstep(0., .45, g));
  n = max(n, 0.);
  c = mix(c + (n - g), c * min(n / g, 4.), .75 * smoothstep(.02, .22, g));
  c = contra(c, u_contrast * .8);
  c = chaud(c, u_warmth) * vec3(1. + .06 * u_tint, 1. - .14 * u_tint, 1. + .06 * u_tint);
  float hi = max(c.r, max(c.g, c.b)), lo = min(c.r, min(c.g, c.b)), sa = hi > 0. ? (hi - lo) / hi : 0.;
  c = satu(c, (u_saturation < 0. ? u_saturation : u_saturation * 1.2) + u_vibrance * (1. - clamp(sa, 0., 1.)) * 1.1 + l_color * texture(m_color, s).r);
  if (u_skin != 0.) {
    float peau = smoothstep(.02, .12, c.r - c.g) * smoothstep(-.02, .06, c.g - c.b) * (1. - smoothstep(.45, .7, sa));
    c = mix(c, satu(c * (1. + .14 * u_skin), -.12 * u_skin) + vec3(.02, .005, 0.) * u_skin, peau);
  }
  c = zone(c, z_sky, texture(ciel, s).r);
  c = zone(c, z_subject, sj);
  c = zone(c, z_background, 1. - sj);
  c = clamp(c, 0., 1.);
  c = vec3(texture(courbes, vec2((c.r * 255. + .5) / 256., .5)).r, texture(courbes, vec2((c.g * 255. + .5) / 256., .5)).g, texture(courbes, vec2((c.b * 255. + .5) / 256., .5)).b);
  c = filtre * c + decalage;
  vec2 q = uv * 2. - 1.;
  float bord = smoothstep(.35, 1.45, length(q * mix(vec2(1.), vec2(min(1., proportion), min(1., 1. / proportion)), .3)));
  c = u_vignette > 0. ? c * (1. - bord * u_vignette * .85) : mix(c, vec3(1.), bord * -u_vignette * .7);
  if (u_grain > 0.) c += (alea(floor(uv * cadreT / rapport)) - .5) * u_grain * .28 * (1. - abs(2. * lum(c) - 1.) * .5);
  o = vec4(clamp(c, 0., 1.), 1.);
}`

type Texture = { t: WebGLTexture; l: number; h: number }
const UNITES = ['img', 'doux', 'fond', 'ciel', 'sujet', 'courbes', 'm_light', 'm_color', 'm_blur', 'm_sharp'] as const

export function ligne(p: Point[], pas: number): Point[] {
  const r: Point[] = [p[0]]
  for (let i = 1; i < p.length; i++) {
    const [ax, ay] = p[i - 1], [bx, by] = p[i]
    const n = Math.max(1, Math.ceil(Math.hypot(bx - ax, by - ay) / pas))
    for (let k = 1; k <= n; k++) r.push([ax + ((bx - ax) * k) / n, ay + ((by - ay) * k) / n])
  }
  return r
}

export function peindre(ctx: CanvasRenderingContext2D, t: Trait, w: number, h: number) {
  const rayon = Math.max(0.75, (t.size * Math.max(w, h)) / 2)
  ctx.globalCompositeOperation = 'lighten'
  for (const [x, y] of ligne(t.points.map(([u, v]) => [u * w, v * h]), Math.max(1, rayon / 5))) {
    const g = ctx.createRadialGradient(x, y, rayon * (1 - t.soft / 100) * 0.98, x, y, rayon)
    g.addColorStop(0, '#fff')
    g.addColorStop(1, '#000')
    ctx.fillStyle = g
    ctx.beginPath()
    ctx.arc(x, y, rayon, 0, Math.PI * 2)
    ctx.fill()
  }
  ctx.globalCompositeOperation = 'source-over'
}

export class Rendu {
  readonly toile = document.createElement('canvas')
  readonly max: number
  w = 1
  h = 1
  private gl: WebGL2RenderingContext
  private progs: Record<'flou' | 'fond' | 'final', WebGLProgram>
  private textures = new Map<string, Texture>()
  private lieux = new Map<WebGLProgram, Map<string, WebGLUniformLocation | null>>()
  private tampon: WebGLFramebuffer
  private fondPret = -1

  constructor() {
    const gl = this.toile.getContext('webgl2', { antialias: false, preserveDrawingBuffer: true, premultipliedAlpha: false })
    if (!gl) throw new Error('Cet appareil ne permet pas la retouche (WebGL 2 indisponible).')
    this.gl = gl
    this.max = Math.min(8192, gl.getParameter(gl.MAX_TEXTURE_SIZE) as number)
    this.progs = { flou: this.programme(FLOU), fond: this.programme(FOND), final: this.programme(FINAL) }
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
    this.tampon = gl.createFramebuffer()!
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
    for (const n of ['ciel', 'sujet', 'm_light', 'm_color', 'm_blur', 'm_sharp', 'doux', 'fond']) this.octets(n, new Uint8Array(4), 1, 1)
  }

  private programme(source: string): WebGLProgram {
    const gl = this.gl
    const p = gl.createProgram()!
    for (const [type, code] of [[gl.VERTEX_SHADER, SOMMET], [gl.FRAGMENT_SHADER, source]] as const) {
      const s = gl.createShader(type)!
      gl.shaderSource(s, code)
      gl.compileShader(s)
      gl.attachShader(p, s)
    }
    gl.bindAttribLocation(p, 0, 'p')
    gl.linkProgram(p)
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(`Rendu indisponible : ${gl.getAttachedShaders(p)!.map((s) => gl.getShaderInfoLog(s)).join(' ')}`)
    this.lieux.set(p, new Map())
    return p
  }

  private lieu(p: WebGLProgram, n: string) {
    const m = this.lieux.get(p)!
    if (!m.has(n)) m.set(n, this.gl.getUniformLocation(p, n))
    return m.get(n)!
  }

  private texture(nom: string, l: number, h: number): Texture {
    const gl = this.gl
    let t = this.textures.get(nom)
    if (!t) { t = { t: gl.createTexture()!, l, h }; this.textures.set(nom, t) }
    t.l = l
    t.h = h
    gl.activeTexture(gl.TEXTURE15)
    gl.bindTexture(gl.TEXTURE_2D, t.t)
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v)
    return t
  }

  private octets(nom: string, data: Uint8Array | null, l: number, h: number, canaux: 1 | 4 = 4) {
    const gl = this.gl
    this.texture(nom, l, h)
    gl.texImage2D(gl.TEXTURE_2D, 0, canaux === 1 ? gl.R8 : gl.RGBA8, l, h, 0, canaux === 1 ? gl.RED : gl.RGBA, gl.UNSIGNED_BYTE, data)
  }

  private toileVers(nom: string, c: HTMLCanvasElement) {
    this.texture(nom, c.width, c.height)
    this.gl.texImage2D(this.gl.TEXTURE_2D, 0, this.gl.RGBA8, this.gl.RGBA, this.gl.UNSIGNED_BYTE, c)
  }

  private passe(p: WebGLProgram, cible: string | null, l: number, h: number, entrees: Record<string, string>, reste: () => void) {
    const gl = this.gl
    if (cible) this.octets(cible, null, l, h)
    gl.bindFramebuffer(gl.FRAMEBUFFER, cible ? this.tampon : null)
    if (cible) gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.textures.get(cible)!.t, 0)
    gl.viewport(0, 0, l, h)
    gl.useProgram(p)
    Object.entries(entrees).forEach(([u, nom], i) => {
      gl.activeTexture(gl.TEXTURE0 + i)
      gl.bindTexture(gl.TEXTURE_2D, this.textures.get(nom)!.t)
      gl.uniform1i(this.lieu(p, u), i)
    })
    gl.uniform1f(this.lieu(p, 'sens'), cible ? 1 : -1)
    reste()
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
  }

  private flouter(source: string, cible: string, l: number, h: number, rayon: number, tours: number) {
    for (let i = 0; i < tours; i++) {
      const r = rayon / 2 ** (tours - 1 - i)
      this.passe(this.progs.flou, 'tmp', l, h, { img: i ? cible : source }, () => this.gl.uniform2f(this.lieu(this.progs.flou, 'pas'), r / l, 0))
      this.passe(this.progs.flou, cible, l, h, { img: 'tmp' }, () => this.gl.uniform2f(this.lieu(this.progs.flou, 'pas'), 0, r / h))
    }
  }

  private reduite(cote: number): Point {
    const k = Math.min(1, cote / Math.max(this.w, this.h))
    return [Math.max(1, Math.round(this.w * k)), Math.max(1, Math.round(this.h * k))]
  }

  image(c: HTMLCanvasElement) {
    this.w = c.width
    this.h = c.height
    this.toileVers('img', c)
    const [l, h] = this.reduite(512)
    this.flouter('img', 'doux', l, h, 2.4, 3)
    this.fondPret = -1
  }

  masque(zone: 'ciel' | 'sujet', m: Masque | null) {
    if (m) this.octets(zone, m.data, m.l, m.h, 1)
    else this.octets(zone, new Uint8Array(4), 1, 1)
    if (zone === 'sujet') this.fondPret = -1
  }

  pinceau(p: Pinceau, traits: Trait[]) {
    const [l, h] = traits.length ? this.reduite(1024) : [1, 1]
    const c = Object.assign(document.createElement('canvas'), { width: l, height: h })
    const ctx = c.getContext('2d')!
    ctx.fillRect(0, 0, l, h)
    for (const t of traits) peindre(ctx, t, l, h)
    this.toileVers(`m_${p}`, c)
  }

  dessiner(r: Retouche, l: number, h: number, plein = false) {
    const gl = this.gl, p = this.progs.final
    const flou = r.blur ?? 0
    if (flou > 0 && this.fondPret !== flou) {
      const [fl, fh] = this.reduite(640)
      this.passe(this.progs.fond, 'arriere', fl, fh, { img: 'img', sujet: 'sujet' }, () => {})
      this.flouter('arriere', 'fond', fl, fh, 0.6 + flou / 16, 4)
      this.fondPret = flou
    }
    this.octets('courbes', tableCourbes(r.curves), 256, 1)
    if (this.toile.width !== l || this.toile.height !== h) { this.toile.width = l; this.toile.height = h }
    this.passe(p, null, l, h, Object.fromEntries(UNITES.map((u) => [u, u])), () => {
      const f = couleurFiltre(r.filter, r.strength)
      const un = (n: string, v: number) => gl.uniform1f(this.lieu(p, n), v)
      gl.uniformMatrix3fv(this.lieu(p, 'versSource'), true, matriceSortie(r, this.w, this.h, plein))
      gl.uniformMatrix3fv(this.lieu(p, 'filtre'), true, f.m)
      un('decalage', f.o)
      const [W, H] = tailleTournee(r, this.w, this.h)
      const cadre = plein ? CADRE_PLEIN : (r.crop ?? CADRE_PLEIN)
      const grand = Math.max(this.w, this.h) / 2048
      un('rapport', Math.max(1, grand * 1.6))
      un('proportion', (cadre[2] * W) / (cadre[3] * H))
      gl.uniform2f(this.lieu(p, 'px'), Math.max(1, grand) / this.w, Math.max(1, grand) / this.h)
      gl.uniform2f(this.lieu(p, 'cadreT'), cadre[2] * W, cadre[3] * H)
      for (const g of REGLAGES) un(`u_${g.cle}`, (r[g.cle] ?? 0) / 100)
      for (const b of PINCEAUX) un(`l_${b}`, (r.local?.[b] ?? 0) / 100)
      for (const z of ZONES) gl.uniform4fv(this.lieu(p, `z_${z.cle}`), REGLAGES_ZONE.map((x) => (r.zones?.[z.cle]?.[x.cle] ?? 0) / 100))
    })
  }

  detruire() { this.gl.getExtension('WEBGL_lose_context')?.loseContext() }
}

export function versSortie(sortie: Matrice, l: number, t: number) {
  const inv = inverse(sortie)
  return (p: Point): Point => { const [x, y] = projeter(inv, p); return [x * l, y * t] }
}

export function echelleSortie(sortie: Matrice, w: number, h: number, l: number, t: number): number {
  const vers = versSortie(sortie, l, t)
  const [ox, oy] = vers([0.5, 0.5]), [ax, ay] = vers([0.501, 0.5]), [bx, by] = vers([0.5, 0.501])
  return Math.sqrt(Math.hypot((ax - ox) / (0.001 * w), (ay - oy) / (0.001 * w)) * Math.hypot((bx - ox) / (0.001 * h), (by - oy) / (0.001 * h))) * Math.max(w, h)
}

export function annoter(ctx: CanvasRenderingContext2D, notes: Note[], sortie: Matrice, w: number, h: number) {
  const { width: l, height: t } = ctx.canvas
  const vers = versSortie(sortie, l, t)
  const echelle = echelleSortie(sortie, w, h, l, t)
  for (const n of notes) {
    const p = n.points.map(vers)
    const taille = n.size * echelle
    ctx.save()
    ctx.strokeStyle = ctx.fillStyle = n.color
    ctx.lineWidth = taille
    ctx.lineCap = ctx.lineJoin = 'round'
    if (n.tool === 'text') {
      ctx.font = `700 ${taille}px 'Bricolage Grotesque', system-ui, sans-serif`
      ctx.textBaseline = 'middle'
      ctx.textAlign = 'center'
      ctx.lineWidth = taille / 7
      const sombre = [1, 3, 5].reduce((s, i) => s + parseInt(n.color.slice(i, i + 2), 16), 0) < 380
      ctx.strokeStyle = sombre ? 'rgb(255 255 255 / 0.85)' : 'rgb(0 0 0 / 0.55)'
      ;(n.text ?? '').split('\n').forEach((s, i, tout) => {
        const y = p[0][1] + (i - (tout.length - 1) / 2) * taille * 1.15
        ctx.strokeText(s, p[0][0], y)
        ctx.fillText(s, p[0][0], y)
      })
    } else {
      if (n.tool === 'highlight') { ctx.globalAlpha = 0.45; ctx.lineCap = 'butt' }
      ctx.beginPath()
      ctx.moveTo(...p[0])
      if (p.length === 1) ctx.lineTo(p[0][0] + 0.01, p[0][1])
      if (n.tool === 'arrow') {
        const [a, b] = [p[0], p[p.length - 1]]
        const angle = Math.atan2(b[1] - a[1], b[0] - a[0]), aile = Math.max(taille * 4, 6)
        ctx.lineTo(...b)
        for (const s of [-0.5, 0.5]) { ctx.moveTo(...b); ctx.lineTo(b[0] - aile * Math.cos(angle + s), b[1] - aile * Math.sin(angle + s)) }
      } else {
        for (let i = 1; i < p.length - 1; i++) ctx.quadraticCurveTo(p[i][0], p[i][1], (p[i][0] + p[i + 1][0]) / 2, (p[i][1] + p[i + 1][1]) / 2)
        if (p.length > 1) ctx.lineTo(...p[p.length - 1])
      }
      ctx.stroke()
    }
    ctx.restore()
  }
}
