const PALETTES = { or: ['#ffd27a', '#ffb14a', '#fff0c8'], rose: ['#ff7fa8', '#ffb3cd', '#ff5c8a'], glace: ['#8fd6ff', '#5aa8ff', '#e2f4ff'], corail: ['#ff7a5c', '#ffb14a', '#ff4f6d'], menthe: ['#7ff0c8', '#4fd6e0', '#e0fff2'], violet: ['#a58bff', '#ff8fd0', '#d9ccff'] }
import type { Lieu } from './lieux'

export type Couleur = keyof typeof PALETTES
export type Pinceau = (c: CanvasRenderingContext2D, l: number, h: number) => [number, number]
export interface Scene { figure: string | Pinceau; couleur: Couleur; lieu: Lieu; sens: number; fete?: number; puis?: Pinceau | null }
interface Nuee { pos: Float32Array; col: Float32Array }
interface Figure { vao: WebGLVertexArrayObject; t: WebGLBuffer[]; debut: number; fin: number; morph: number; der: Nuee | null; sens: number }
interface Programme { p: WebGLProgram; u: Record<string, WebGLUniformLocation | null> }
type Gl = WebGL2RenderingContext

const N = 15000, SALVES = 14, PAR_SALVE = 420, DEPART = 0.95, MARGE = 1.14, VOYAGE = 1.6, ATTENTE = 0.6
const rvb = (h: string) => [1, 3, 5].map((k) => parseInt(h.slice(k, k + 2), 16) / 255)

const COMMUN = `#version 300 es
precision highp float;
uniform float uAspect, uPortrait; uniform vec2 uCam; uniform float uPx, uLum;
float h(float n){ return fract(sin(n*127.1)*43758.5453); }
vec3 h3(float n){ return vec3(h(n), h(n+17.3), h(n+41.7)); }
vec3 sphere(vec3 r){ float z=r.x*2.-1., a=r.y*6.2832; return vec3(sqrt(1.-z*z)*vec2(cos(a),sin(a)), z); }
vec4 projeter(vec3 p){
  p.x -= uCam.x*p.z*.35; p.y -= uCam.y*p.z*.35;
  float d = 2.4/(2.4-p.z);
  return vec4(p.x*d/uAspect, p.y*d, 0., 1.);
}`
const VS_FIGURE = `${COMMUN}
layout(location=0) in vec3 aCible; layout(location=1) in vec3 aCoul; layout(location=2) in vec3 aAvant; layout(location=3) in vec3 aCoulAvant;
uniform float uT, uFin, uMorph, uSol, uEclat, uVent; uniform vec2 uCentre;
out vec4 vC;
void main(){
  float id=float(gl_VertexID); vec3 r=h3(id), q=h3(id+5000.);
  vec3 cible=mix(aAvant,aCible,smoothstep(0.,1.,clamp(uMorph*1.6-r.x*.6,0.,1.)));
  float tourb=sin(3.14159*clamp(uMorph*1.6-r.x*.6,0.,1.));
  cible+=tourb*(sphere(q)*.32);
  vec3 coul=mix(aCoulAvant,aCoul,clamp(uMorph*1.6-r.x*.6,0.,1.));
  vec3 p; float a, s;
  vec3 C=vec3(uCentre,0.);
  if(uT<${DEPART}){
    float k=clamp((uT-r.x*.16)/${DEPART},0.,1.); k=1.-pow(1.-k,2.2);
    p=mix(vec3(uCentre.x-.12,uSol,0.),C,k); p.x+=sin(k*9.+id)*.004+(r.y-.5)*.012*(1.-k); p.y-=r.x*r.z*.03;
    a=r.y<.05? .9 : .0; a*=step(.01,k); s=1.5; coul=vec3(1.,.85,.6);
  } else {
    float t=uT-${DEPART};
    vec3 dir=sphere(r)*(.35+.65*pow(q.x,.33));
    vec3 e=C+dir*.92*(1.-exp(-3.6*t)); e.y-=.16*t*t*(1.-smoothstep(.4,1.4,t));
    float m=smoothstep(0.,1.,clamp((t-.38-q.y*.55)/.95,0.,1.));
    p=mix(e,cible,m);
    p+=m*vec3(sin(uT*1.7+id),cos(uT*1.3+id*1.7),sin(uT*1.1+id*2.3))*vec3(.0022,.0022,.03);
    float flash=exp(-t*5.);
    float sc=.62+.38*sin(uT*(3.+q.z*6.)+id*2.1); sc=mix(sc,1.6,step(.985,h(id+floor(uT*7.+r.y*9.))));
    a=mix(1.,.62*sc,m);a*=mix(.05,1.,smoothstep(0.,.42,t))*mix(uEclat,1.,m); s=mix(1.35,1.,m)+flash*.6;
    coul=mix(vec3(1.,.96,.88),coul,smoothstep(0.,.35,t));
  }
  if(uFin>0.){
    float t=max(0.,uFin-r.y*.35);
    p+=sphere(q)*.5*(1.-exp(-1.8*t)); p.y-=.42*t*t; a*=pow(max(0.,1.-t/(1.1+r.z*.7)),1.6); s*=1.1; p.x+=uVent*(.55+.5*r.x);
  }
  gl_Position=projeter(p); gl_PointSize=s*uPx*(1.6+r.z*1.5);
  vC=vec4(coul,a*uLum); if(a<=.004) gl_Position=vec4(9.);
}`
const VS_SALVES = `${COMMUN}
uniform float uTemps, uFete, uSol; uniform vec3 uPal[6];
out vec4 vC;
void main(){
  int g=gl_VertexID/${PAR_SALVE}; float id=float(gl_VertexID), fg=float(g);
  float per=3.3+h(fg)*1.5, tt=uTemps/per+h(fg+9.)*3., cyc=floor(tt), t=fract(tt)*per;
  float gr=fg*31.+cyc*7.7; vec3 r=h3(id*.71+cyc), k=h3(gr);
  float actif=step(h(gr+3.),uFete);
  vec3 C=vec3((k.x*2.-1.)*uAspect*.86, mix(.18,.86,k.y), -.7-k.z*1.3); C.x*=1.45;
  float type=h(gr+77.), T0=.8; vec3 p; float a,s=1.;
  vec3 coul=mix(uPal[int(h(gr+5.)*5.99)],uPal[int(h(gr+6.)*5.99)],step(.55,r.z));
  if(t<T0){ float e=clamp((t-r.x*.14)/T0,0.,1.); e=1.-pow(1.-e,2.); p=mix(vec3(C.x*.86,uSol,C.z),C,e); a=r.y<.09? .55*step(.01,e):0.; coul=vec3(1.,.8,.5); }
  else {
    float u=t-T0; vec3 d=sphere(r);
    float R=.42+.3*h(gr+8.);
    if(type<.24){ d=normalize(vec3(d.xy,d.z*.12)); d*=.96+.06*r.x; coul=mix(coul,vec3(1.),.25); }
    else if(type<.52){ d*=.45+.55*pow(r.x,.4); coul=mix(vec3(1.,.72,.32),vec3(1.,.9,.65),r.y); R*=1.12; }
    else d*=.82+.2*r.y;
    float fr=type<.52&&type>=.24? 1.7:3.1;
    p=C+d*R*(1.-exp(-fr*u)); p.y-=(type<.52&&type>=.24? .13:.075)*u*u;
    float vie=type<.52&&type>=.24? 2.4:1.7;
    a=pow(max(0.,1.-u/(vie*(.7+.4*r.x))),1.5)*(u>.7? .55+.45*sin(u*40.+id):1.);
    a*=mix(.12,1.,smoothstep(0.,.3,u)); coul=mix(vec3(1.),coul,smoothstep(0.,.25,u));
  }
  a*=actif*1.15; gl_Position=projeter(p); gl_PointSize=s*uPx*(1.5+r.z*1.3);
  vC=vec4(coul,a*uLum); if(a<=.004) gl_Position=vec4(9.);
}`
const FS_POINT = `#version 300 es
precision mediump float; in vec4 vC; out vec4 o;
void main(){ float d=length(gl_PointCoord-.5)*2.; float k=smoothstep(1.,.0,d); o=vec4(vC.rgb*vC.a*(k*k*1.1+smoothstep(.45,.0,d)*.6),1.); }`
const VS_PLEIN = `#version 300 es
out vec2 uv; void main(){ vec2 p=vec2(gl_VertexID==1?3.:-1., gl_VertexID==2?3.:-1.); uv=p*.5+.5; gl_Position=vec4(p,0.,1.); }`
const FS_TRAINE = `#version 300 es
precision highp float; in vec2 uv; out vec4 o; uniform sampler2D uTex; uniform float uGarde;
void main(){ o=vec4(max(vec3(0.),texture(uTex,uv+vec2(0.,.00035)).rgb*uGarde-.0035),1.); }`
const FS_IMAGE = `#version 300 es
precision highp float; in vec2 uv; out vec4 o;
uniform sampler2D uTex, uPresA, uLoinA, uPresB, uLoinB; uniform float uAspect, uTemps, uSol, uNiv, uHaut, uLarge, uMele, uAurore, uHoule, uVite; uniform vec2 uCam, uPas; uniform vec3 uCiel[3], uEau;
float h2(vec2 p){ return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453); }
float bruit(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f); return mix(mix(h2(i),h2(i+vec2(1,0)),f.x),mix(h2(i+vec2(0,1)),h2(i+vec2(1,1)),f.x),f.y); }
float fbm(vec2 p){ return bruit(p)*.5+bruit(p*2.1+3.)*.27+bruit(p*4.3+7.)*.15+bruit(p*8.7)*.08; }
vec3 doux(vec2 u,float n){ vec2 e=exp2(n)*.62/vec2(textureSize(uTex,0)); return .25*(textureLod(uTex,u+e*vec2(.38,.92),n).rgb+textureLod(uTex,u+e*vec2(-.92,.38),n).rgb+textureLod(uTex,u-e*vec2(.38,.92),n).rgb+textureLod(uTex,u-e*vec2(-.92,.38),n).rgb); }
vec3 lueur(vec2 u){ return textureLod(uTex,u,2.).rgb*.42+textureLod(uTex,u,3.5).rgb*.42+doux(u,5.)*.6+doux(u,uNiv-3.)*.75; }
vec4 decor(sampler2D A, sampler2D B, vec2 q, float pas, float cote){
  float x=q.x/uLarge+pas, k=floor(x+.5);
  vec2 t=vec2(x-k+.5,q.y); if(t.y>.995) return vec4(0.);
  if(k<.5&&k>-.5) return textureLod(A,t,0.);
  if(k*cote>.5&&k*cote<1.5) return textureLod(B,t,0.);
  return vec4(0.);
}
vec4 plan(int n, vec2 q){
  if(uVite<.002) return n==0? decor(uLoinA,uLoinB,q,uPas.y,uMele):decor(uPresA,uPresB,q,uPas.x,uMele);
  vec4 s=vec4(0.); float j=h2(gl_FragCoord.xy)/6.;
  for(int k=0;k<6;k++){ vec2 e=vec2((float(k)/6.+j-.5)*uVite*uLarge*(n==0? .5:1.),0.); s+=n==0? decor(uLoinA,uLoinB,q+e,uPas.y,uMele):decor(uPresA,uPresB,q+e,uPas.x,uMele); }
  return s/6.;
}
vec3 monde(vec2 u){
  float y=(u.y-uSol)/(1.-uSol);
  vec3 ciel=mix(uCiel[1],uCiel[0],smoothstep(0.,.72,y))+uCiel[2]*.62*exp(-y*7.);
  vec2 g=vec2(u.x*uAspect,u.y)*58.+uCam*.6+vec2(uPas.y*3.,0.); vec2 gi=floor(g); float e=h2(gi);
  if(e>.955) ciel+=smoothstep(.16,.0,length(fract(g)-.5-.3*(vec2(h2(gi+3.),h2(gi+8.))-.5)))*(.35+.4*sin(uTemps*(1.+e*3.)+e*90.))*smoothstep(.1,.5,y);
  if(uAurore>.01){
    float x=u.x*uAspect*1.6, b=fbm(vec2(x*1.3+uTemps*.05,uTemps*.04)), v=y-.22-b*.42;
    float r=fbm(vec2(x*9.+b*7.,uTemps*.12)); ciel+=uAurore*smoothstep(0.,.03,v)*exp(-v*4.2)*(.3+r*.9)*mix(vec3(.12,.95,.62),vec3(.55,.3,1.),smoothstep(.02,.42,v))*.95;
  }
  vec3 halo=doux(u,uNiv-3.)+textureLod(uTex,vec2(.5,.62),uNiv).rgb*.8;
  float fumee=fbm(vec2(u.x*uAspect*2.2-uTemps*.035+uPas.y*2.,u.y*3.2+uTemps*.012));
  ciel+=halo*(.12+1.5*smoothstep(.36,.75,fumee))+textureLod(uTex,u,0.).rgb*1.25;
  vec2 q=vec2((u.x-.5)*uAspect/uHaut,(u.y-uSol)/uHaut*.96+.04);
  if(q.y<1.) for(int n=0;n<2;n++){
    vec2 z=q-vec2(uCam.x*(n==0? .008:.022),0.); vec4 d=plan(n,z);
    if(d.a>.003){
      float bord=max(0.,d.a-plan(n,z+vec2(0.,.012)).a), clair=smoothstep(.55,.95,max(d.r,max(d.g,d.b)));
      vec3 c=d.rgb*(.82+.5*clair*(.86+.14*sin(uTemps*2.3+h2(floor(z*90.))*40.)));
      if(n==0) c=mix(c,uCiel[1]*d.a,.26);
      ciel=ciel*(1.-d.a)+c+d.a*halo*(n==0? .16:.09)+halo*bord*.75;
    }
  }
  return ciel+lueur(u)*(q.y<1.? .7:1.);
}
void main(){
  vec3 c;
  if(uv.y>uSol) c=monde(uv);
  else {
    float d=(uSol-uv.y)/uSol, f=1./(d+.06);
    float o1=bruit(vec2((uv.x*uAspect+uPas.x*.6)*9.*f*.35,f*7.+uTemps*1.1))-.5, o2=bruit(vec2((uv.x*uAspect+uPas.x*.6)*26.,f*22.-uTemps*1.7))-.5;
    vec2 m=vec2(uv.x+(o1*.05+o2*.022)*(.25+d)*uHoule*2., uSol+.002+(uSol-uv.y)*mix(1.5,3.6,smoothstep(.1,1.,d))+o1*.05*d);
    c=monde(m)*mix(.86,.6,d)*uEau;
    c+=textureLod(uTex,vec2(uv.x,uSol+.3),uNiv-1.5).rgb*(.25+o2*.8)*.5+uCiel[2]*.05*(o2+.5)*uHoule;
    c+=smoothstep(.02,.0,d)*.05;
  }
  vec2 v=uv-.5; c*=1.-dot(v,v)*.55;
  c=c/(1.+max(c.r,max(c.g,c.b))*.42)*1.12; c=pow(c,vec3(.94));
  c+=(h2(gl_FragCoord.xy+fract(uTemps))-.5)*.018;
  o=vec4(c,1.);
}`

function programme(gl: Gl, vs: string, fs: string): Programme {
  const p = gl.createProgram()
  for (const [t, s] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]] as const) {
    const o = gl.createShader(t)!
    gl.shaderSource(o, s)
    gl.compileShader(o)
    if (!gl.getShaderParameter(o, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(o) ?? 'shader')
    gl.attachShader(p, o)
  }
  gl.linkProgram(p)
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) ?? 'programme')
  const u: Programme['u'] = {}
  for (let k = 0; k < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); k++) { const n = gl.getActiveUniform(p, k)!.name.replace('[0]', ''); u[n] = gl.getUniformLocation(p, n) }
  return { p, u }
}

function echantillon(dessiner: Pinceau, ratioMax: number, couleurs: string[] | null): Nuee {
  const L = 900, H = 520, cv = document.createElement('canvas')
  cv.width = L
  cv.height = H
  const cx = cv.getContext('2d', { willReadFrequently: true })!
  cx.fillStyle = '#fff'
  const [larg, haut] = dessiner(cx, L, H)
  const px = cx.getImageData(0, 0, L, H).data, plein: number[] = [], bord: number[] = []
  const a = (x: number, y: number) => px[(y * L + x) * 4 + 3] > 128
  for (let y = 2; y < H - 2; y++) for (let x = 2; x < L - 2; x++) if (a(x, y)) {
    plein.push(x, y)
    const i = (y * L + x) * 4, dif = (j: number) => !couleurs && Math.abs(px[i] - px[j]) + Math.abs(px[i + 2] - px[j + 2]) > 40
    if (!a(x - 2, y) || !a(x + 2, y) || !a(x, y - 2) || !a(x, y + 2) || dif(i + 8) || dif(i + L * 8)) bord.push(x, y)
  }
  const pos = new Float32Array(N * 3), col = new Float32Array(N * 3), e = ratioMax / Math.max(larg / 2, (haut / 2) * (couleurs ? 1.7 : 1.45))
  if (!plein.length) return { pos, col }
  const pal = couleurs?.map(rvb)
  for (let n = 0; n < N; n++) {
    const s = n % 5 < 2 ? bord : plein, k = Math.floor((Math.random() * s.length) / 2) * 2, x = s[k], y = s[k + 1], i = (y * L + x) * 4
    pos.set([(x + Math.random() - L / 2) * e, (H / 2 - y - Math.random()) * e, (Math.random() - 0.5) * 0.09], n * 3)
    let c = pal ? pal[Math.min(pal.length - 1, Math.floor(((x - (L - larg) / 2) / larg) * 1.999 + Math.random() * 0.9))] : [px[i] / 255, px[i + 1] / 255, px[i + 2] / 255]
    if (pal && n % 5 < 2) c = c.map((v) => v * 0.55 + 0.45)
    col.set(c, n * 3)
  }
  return { pos, col }
}
const texte = (t: string, police: string): Pinceau => (cx, L, H) => {
  cx.textAlign = 'center'
  cx.textBaseline = 'middle'
  let c = 420
  cx.font = `800 ${c}px ${police}`
  c *= Math.min(1, (L - 40) / cx.measureText(t).width)
  cx.font = `800 ${c}px ${police}`
  cx.fillText(t, L / 2, H / 2 + c * 0.04)
  return [cx.measureText(t).width, c * 0.75]
}
const adouci = (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2)

export interface Feu { avancer(dt: number): void; scene(s: Scene): void; refaire(): void; pencher(x: number, y: number): void; lancer(): void; arreter(): void }

export function feu(toile: HTMLCanvasElement, { police, reduit = false }: { police: string; reduit?: boolean }): Feu | null {
  const contexte = toile.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'high-performance' })
  if (!contexte) return null
  const gl: Gl = contexte
  const hdr = gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float')
  const pf = programme(gl, VS_FIGURE, FS_POINT), ps = programme(gl, VS_SALVES, FS_POINT), pt = programme(gl, VS_PLEIN, FS_TRAINE), pi = programme(gl, VS_PLEIN, FS_IMAGE)
  const vide = gl.createVertexArray()
  const creer = (): Figure => {
    const vao = gl.createVertexArray(), t = [0, 1, 2, 3].map(() => gl.createBuffer())
    gl.bindVertexArray(vao)
    t.forEach((b, k) => { gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, N * 12, gl.DYNAMIC_DRAW); gl.enableVertexAttribArray(k); gl.vertexAttribPointer(k, 3, gl.FLOAT, false, 0, 0) })
    return { vao, t, debut: -99, fin: Number.POSITIVE_INFINITY, morph: Number.POSITIVE_INFINITY, der: null, sens: 0 }
  }
  const texture = () => {
    const t = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, t)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v)
    return t
  }
  const papier = document.createElement('canvas')
  const pinceau = papier.getContext('2d')!
  let decors = [0, 1].map(() => ({ pres: texture(), loin: texture() }))
  let lieuA: Lieu | null = null, lieuB: Lieu | null = null, depart = -99, origine = 0, sens = 1, vus: Scene | null = null
  let echelle = 1, lent = 0
  let ici = creer(), avant = creer(), L = 0, H = 0, n = 0, temps = 0, fete = 1, feteVue = 1, boucle = 0, dernier = 0, gx = 0, gy = 0
  let cibles: { tex: WebGLTexture; f: WebGLFramebuffer }[] = []
  let suite: { figure: Pinceau; apres: number } | null = null
  const cam: [number, number] = [0, 0]
  const pal = new Float32Array(Object.values(PALETTES).flatMap((p) => rvb(p[0])))
  const remplir = (b: WebGLBuffer, d: Float32Array) => { gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferSubData(gl.ARRAY_BUFFER, 0, d) }
  function tailler() {
    const r = toile.getBoundingClientRect(), e = Math.min(devicePixelRatio || 1, Math.sqrt(1.5e6 / Math.max(1, r.width * r.height))) * echelle
    const l = Math.max(2, Math.round(r.width * e)), h = Math.max(2, Math.round(r.height * e))
    if (l === L && h === H) return
    L = toile.width = l; H = toile.height = h
    for (const c of cibles) { gl.deleteTexture(c.tex); gl.deleteFramebuffer(c.f) }
    cibles = [0, 1].map(() => {
      const tex = gl.createTexture(), f = gl.createFramebuffer(); gl.bindTexture(gl.TEXTURE_2D, tex)
      gl.texStorage2D(gl.TEXTURE_2D, Math.floor(Math.log2(Math.max(L, H))) + 1, hdr ? gl.RGBA16F : gl.RGBA8, L, H)
      for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v)
      gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0); gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT); return { tex, f }
    })
  }
  const large = () => L > H * 1.05
  const cadre = (): { centre: [number, number]; max: number; sol: number; haut: number; cote: number } => { const a = L / H; return large() ? { centre: [a * 0.44, 0.42], max: a * 0.42, sol: 0.2, haut: 0.32, cote: 0.22 } : { centre: [0, 0.4], max: a * 0.86, sol: 0.17, haut: 0.185, cote: 0 } }
  const placer = (d: Nuee, centre: number[]) => { for (let k = 0; k < d.pos.length; k += 3) { d.pos[k] += centre[0]; d.pos[k + 1] += centre[1] } return d }
  const forme = (quoi: string | Pinceau, couleur: Couleur) => { const c = cadre(), mot = typeof quoi === 'string'; return placer(echantillon(mot ? texte(quoi, police) : quoi, mot ? c.max : Math.min(c.max, 0.5), mot ? PALETTES[couleur] : null), c.centre) }
  const demi = () => { const c = cadre(); return ((L / H / 2) * MARGE) / c.haut }
  function peindre(lieu: Lieu, d: { pres: WebGLTexture; loin: WebGLTexture }) {
    const c = cadre(), l = demi(), w = Math.min(2048, Math.round(L * MARGE)), u = w / (l * 200), decale = (c.cote * L) / H / c.haut * 100
    papier.width = w
    papier.height = Math.round((u * 100) / 0.96)
    for (const [t, dessine] of [[d.loin, lieu.loin], [d.pres, lieu.pres]] as const) {
      pinceau.setTransform(1, 0, 0, 1, 0, 0)
      pinceau.clearRect(0, 0, papier.width, papier.height)
      pinceau.setTransform(u, 0, 0, u, w / 2 + decale * u, u * 100)
      dessine(pinceau, l * 100 + decale)
      gl.bindTexture(gl.TEXTURE_2D, t)
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true)
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true)
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, papier)
    }
  }
  const trajet = (retard: number) => { const t = Math.min(1, Math.max(0, (temps - depart) / VOYAGE)); return origine + (1 - origine) * adouci(t ** retard) }
  function dessin(dt: number) {
    tailler(); const c = cadre(), a = L / H, fin = Math.sqrt(L * H) / 620, px = Math.max(1, fin), lum = Math.min(1, fin * fin)
    feteVue += (fete - feteVue) * Math.min(1, dt * 1.5)
    cam[0] += (gx + Math.sin(temps * 0.23) * 0.35 - cam[0]) * Math.min(1, dt * 3); cam[1] += (gy + Math.sin(temps * 0.17) * 0.15 - cam[1]) * Math.min(1, dt * 3)
    const lue = cibles[n], ecrite = cibles[1 - n]; n = 1 - n
    gl.viewport(0, 0, L, H); gl.disable(gl.BLEND); gl.bindFramebuffer(gl.FRAMEBUFFER, ecrite.f); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, lue.tex)
    gl.bindVertexArray(vide); gl.useProgram(pt.p); gl.uniform1f(pt.u.uGarde, reduit ? 0 : 0.83 ** (dt * 60)); gl.drawArrays(gl.TRIANGLES, 0, 3)
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE)
    const commun = (p: Programme) => { gl.useProgram(p.p); gl.uniform1f(p.u.uAspect, a); gl.uniform2f(p.u.uCam, ...cam); gl.uniform1f(p.u.uPx, px); gl.uniform1f(p.u.uLum, lum); gl.uniform1f(p.u.uSol, c.sol * 2 - 1) }
    const force = Math.min(1, dt * 60 * 0.42 + (reduit ? 1 : 0)); gl.blendColor(force, force, force, 1); gl.blendFunc(gl.CONSTANT_COLOR, gl.ONE)
    if (!reduit) { commun(ps); gl.uniform1f(ps.u.uTemps, temps); gl.uniform1f(ps.u.uFete, feteVue); gl.uniform3fv(ps.u.uPal, pal); gl.drawArrays(gl.POINTS, 0, SALVES * PAR_SALVE) }
    commun(pf); gl.uniform2f(pf.u.uCentre, ...c.centre); gl.uniform1f(pf.u.uEclat, large() ? 0.4 : 0.8)
    for (const f of [avant, ici]) {
      const fin = temps - f.fin
      if (!f.der || temps < f.debut || fin > 2.4) continue
      gl.bindVertexArray(f.vao); gl.uniform1f(pf.u.uT, reduit ? 9 : temps - f.debut); gl.uniform1f(pf.u.uFin, Math.max(0, fin)); gl.uniform1f(pf.u.uVent, fin > 0 ? -f.sens * trajet(1) * demi() * cadre().haut * 4 : 0); gl.uniform1f(pf.u.uMorph, reduit ? 1 : Math.max(0, Math.min(1, (temps - f.morph) / 2.2))); gl.drawArrays(gl.POINTS, 0, N)
    }
    gl.disable(gl.BLEND); gl.bindTexture(gl.TEXTURE_2D, ecrite.tex); gl.generateMipmap(gl.TEXTURE_2D)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.bindVertexArray(vide); gl.useProgram(pi.p)
    const A = lieuA ?? lieuB, B = lieuB
    if (!A || !B) return
    const pres = trajet(1), loin = trajet(1.35), vite = Math.min(0.12, Math.abs(pres - passe) * 0.9)
    passe = pres
    const mele = (x: string, y: string) => { const [p, q] = [rvb(x), rvb(y)], k = Math.max(0, Math.min(1, loin)); return p.map((v, i) => v + (q[i] - v) * k) }
    const u = pi.u, k = Math.max(0, Math.min(1, loin))
    ;[decors[0].pres, decors[0].loin, decors[1].pres, decors[1].loin].forEach((t, i) => { gl.activeTexture(gl.TEXTURE1 + i); gl.bindTexture(gl.TEXTURE_2D, t) })
    gl.activeTexture(gl.TEXTURE0)
    gl.uniform1i(u.uPresA, 1); gl.uniform1i(u.uLoinA, 2); gl.uniform1i(u.uPresB, 3); gl.uniform1i(u.uLoinB, 4)
    gl.uniform3fv(u.uCiel, [...mele(A.haut, B.haut), ...mele(A.bas, B.bas), ...mele(A.lueur, B.lueur)])
    gl.uniform3fv(u.uEau, mele(A.eau, B.eau))
    gl.uniform1f(u.uAurore, (A.aurore ?? 0) * (1 - k) + (B.aurore ?? 0) * k)
    gl.uniform1f(u.uHoule, A.calme * (1 - k) + B.calme * k)
    gl.uniform1f(u.uAspect, a); gl.uniform1f(u.uTemps, temps); gl.uniform1f(u.uSol, c.sol); gl.uniform1f(u.uHaut, c.haut); gl.uniform1f(u.uLarge, demi() * 2)
    gl.uniform1f(u.uMele, sens); gl.uniform1f(u.uVite, dt > 0 && pres < 1 ? vite : 0); gl.uniform2f(u.uPas, pres * sens, loin * sens)
    gl.uniform1f(u.uNiv, Math.floor(Math.log2(Math.max(L, H)))); gl.uniform2f(u.uCam, cam[0], cam[1])
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }
  let passe = 1
  function charger(f: Figure, d: Nuee) { remplir(f.t[0], d.pos); remplir(f.t[1], d.col); remplir(f.t[2], d.pos); remplir(f.t[3], d.col); f.der = d }
  function transformer(d: Nuee) {
    if (!ici.der) return
    remplir(ici.t[2], ici.der.pos); remplir(ici.t[3], ici.der.col); remplir(ici.t[0], d.pos); remplir(ici.t[1], d.col)
    ici.der = d
    ici.morph = temps
  }
  const api: Feu = {
    avancer(dt) {
      temps += dt
      if (suite && temps - ici.debut > suite.apres) { transformer(forme(suite.figure, 'or')); fete = 1; suite = null }
      dessin(dt)
    },
    scene(s) {
      tailler()
      const premiere = !lieuB
      ;[avant, ici] = [ici, avant]
      avant.fin = Math.min(avant.fin, temps)
      avant.sens = s.sens
      if (premiere) { lieuA = lieuB = s.lieu; peindre(s.lieu, decors[1]); depart = -99; origine = 0 } else {
        const e = trajet(1)
        decors = [decors[1], decors[0]]
        lieuA = lieuB
        lieuB = s.lieu
        peindre(s.lieu, decors[1])
        origine = e < 0.5 ? 0 : (1 - e) * (s.sens === sens ? -1 : 1)
        sens = s.sens
        depart = reduit ? -99 : temps
        passe = origine
      }
      ici.debut = temps + (premiere ? 0.1 : ATTENTE)
      ici.fin = ici.morph = Number.POSITIVE_INFINITY
      charger(ici, forme(s.figure, s.couleur))
      fete = s.fete ?? 0.25
      suite = s.puis ? { figure: s.puis, apres: 5.2 } : null
      vus = s
      if (reduit) { avant.fin = -99; ici.debut = temps; suite = null; dessin(1) }
    },
    refaire() {
      if (!vus || !lieuB) return
      const [l, h] = [L, H]
      tailler()
      if (l === L && h === H) return
      depart = -99
      peindre(lieuB, decors[1])
      charger(ici, forme(vus.puis && !suite && !reduit ? vus.puis : vus.figure, vus.couleur))
      if (reduit) dessin(1)
    },
    pencher(x, y) { gx = x; gy = y },
    lancer() {
      if (reduit) return
      const t = (ms: number) => {
        const dt = Math.min(0.05, (ms - (dernier || ms)) / 1000)
        dernier = ms
        lent = lent * 0.95 + dt * 0.05
        if (lent > 0.026 && echelle > 0.5 && temps > 1) { echelle *= 0.8; lent = 0 }
        api.avancer(dt)
        boucle = requestAnimationFrame(t)
      }
      boucle = requestAnimationFrame(t)
    },
    arreter() { cancelAnimationFrame(boucle); gl.getExtension('WEBGL_lose_context')?.loseContext() },
  }
  return api
}
