// Live preview on the graphics card. The colour maths mirrors `shade` in src/engine.rs; tests/parity.mjs compares the two.
const VERT = `attribute vec2 p; uniform mat3 place; varying vec2 uv, o;
void main(){ o = vec2(p.x*.5+.5, .5-p.y*.5); uv = (place*vec3(o, 1.)).xy; gl_Position = vec4(p, 0., 1.); }`;
const FRAG = `precision highp float; varying vec2 uv, o; uniform sampler2D tex, lut, softTex, maskTex, skyTex, rimTex, seeTex; uniform vec2 px;
uniform float bright, contrast, color, warmth, tint, shadows, highlights, detail, vignette, rescue, haze, blacks, whites, vibrance, clarity, sky, bottom;
uniform float obj[5], rest[5]; uniform float zones, showMask, useLut, useMix, mixOnly, hidden, see; uniform vec3 mixer[8];
uniform float fSat, fCon, fWarm, fFade, fTone, fAmt; uniform vec3 fDark, fLight;
float lum(vec3 c){ return dot(c, vec3(.2126,.7152,.0722)); }
vec3 sat(vec3 c){ return clamp(c, 0., 1.); }
vec3 con(vec3 c, float k){ if (k <= 0.) return (c-.5)*(1.+k*.7)+.5; vec3 s = c*c*(3.-2.*c); return mix(c, mix(s, s*s*(3.-2.*s), .5*k), k); }
vec3 warm(vec3 c, float t){ return c*vec3(1.+.2*t, 1.+.02*t, 1.-.24*t); }
vec3 hsv(vec3 c){ vec4 K = vec4(0., -1./3., 2./3., -1.); vec4 p = mix(vec4(c.bg, K.wz), vec4(c.gb, K.xy), step(c.b, c.g)); vec4 q = mix(vec4(p.xyw, c.r), vec4(c.r, p.yzx), step(p.x, c.r));
  float d = q.x - min(q.w, q.y); return vec3(abs(q.z + (q.w - q.y)/(6.*d + 1e-6)), d/(q.x + 1e-6), q.x); }
vec3 rgb(vec3 c){ vec3 p = abs(fract(c.xxx + vec3(1., 2./3., 1./3.))*6. - 3.); return c.z*mix(vec3(1.), clamp(p - 1., 0., 1.), c.y); }
float near(float h, float at, float lo, float hi){ float d = fract(h - at + .5) - .5; return d < 0. ? max(0., 1. + d/lo) : max(0., 1. - d/hi); }
float curve(float v){ return texture2D(lut, vec2(v*.99609+.00195, .5)).r; }
void main(){
  vec4 t = texture2D(tex, uv); vec3 c = t.rgb; float m = zones > 0. ? texture2D(maskTex, uv).r : 0.;
  float zB = 0., zC = 0., zS = 0., zW = 0., zD = 0.;
  if (zones > 0.) { zB = mix(rest[0], obj[0], m); zC = mix(rest[1], obj[1], m); zS = mix(rest[2], obj[2], m); zW = mix(rest[3], obj[3], m); zD = mix(rest[4], obj[4], m); }
  float d = clamp(detail + zD, -1., 1.5);
  if (d != 0.) {
    vec3 a = texture2D(tex, uv+vec2(px.x,0.)).rgb + texture2D(tex, uv-vec2(px.x,0.)).rgb + texture2D(tex, uv+vec2(0.,px.y)).rgb + texture2D(tex, uv-vec2(0.,px.y)).rgb;
    a += .7*(texture2D(tex, uv+px).rgb + texture2D(tex, uv-px).rgb + texture2D(tex, uv+vec2(px.x,-px.y)).rgb + texture2D(tex, uv+vec2(-px.x,px.y)).rgb); a /= 6.8;
    c = d > 0. ? sat(c + (c-a)*d*1.6) : mix(c, a, -d);
  }
  float hid = hidden*m; if (hid > 0.) c = sat(c*(1. - .1*hid) + 2.*hid*clamp(lum(c) - texture2D(softTex, uv).r, -.2, .2));
  if (clarity != 0.) { float l = lum(c); c = sat(c*(1. + clarity*1.3*clamp(l - texture2D(softTex, uv).r, -.25, .25)*(1. - l*.5)/max(l, .12))); }
  c = max(c - haze*.5, 0.)/(1. - haze*.5);
  if (rescue > 0.) { float g = 1. + 2.4*rescue, l = max(lum(c), .001); c = sat(mix(c*pow(l, g - 1.), pow(c, vec3(g)), .42)); }
  if (blacks < 0.) c = (c + blacks*.2)/(1. + blacks*.2); else c += blacks*.16*(1. - c);
  c = sat(whites > 0. ? c*(1. + whites*.3) : c*(1. + whites*.25*smoothstep(.3, 1., lum(c))));
  float b = bright + zB;
  if (b != 0.) { vec3 n = pow(c, vec3(2.2))*exp2(b*1.7); if (b > 0.) n = mix(n, 1. - exp(-n*1.6), smoothstep(.6, 1.6, n)); c = pow(sat(n), vec3(1./2.2)); }
  if (shadows != 0. || highlights != 0.) { float l = lum(c), h = smoothstep(.45, 1., l); c *= 1. + shadows*.8*(1. - smoothstep(0., .55, l)); c = highlights < 0. ? c*(1. + highlights*.32*h) : c + (1. - c)*highlights*.6*h; }
  c = sat(warm(c, warmth + zW)*vec3(1.+.06*tint, 1.-.1*tint, 1.+.06*tint));
  c = con(con(c, contrast), zC); c = sat(mix(vec3(lum(c)), c, 1. + color)); if (zS != 0.) c = sat(mix(vec3(lum(c)), c, 1. + zS));
  if (vibrance != 0.) { float s = max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b)); c = sat(mix(vec3(lum(c)), c, 1. + vibrance*1.2*(1. - s)*(vibrance > 0. ? smoothstep(0., .06, s) : 1.))); }
  if (useMix > 0.) {
    vec3 h = hsv(c), a = vec3(0.);
    a += mixer[0]*near(h.x, 0., .111, .083); a += mixer[1]*near(h.x, .083, .083, .084); a += mixer[2]*near(h.x, .167, .084, .166); a += mixer[3]*near(h.x, .333, .166, .167);
    a += mixer[4]*near(h.x, .5, .167, .125); a += mixer[5]*near(h.x, .625, .125, .139); a += mixer[6]*near(h.x, .764, .139, .125); a += mixer[7]*near(h.x, .889, .125, .111);
    a *= mix(1., m, mixOnly); float on = smoothstep(.02, .15, h.y); h.x = fract(h.x + a.x*.09*on + 1.); h.y = clamp(h.y*(1. + a.y*on), 0., 1.); h.z = clamp(h.z*(1. + a.z*.55*on*h.y), 0., 1.); c = rgb(h);
  }
  if (useLut > 0.) { c = sat(c); c = vec3(curve(c.r), curve(c.g), curve(c.b)); }
  if (fAmt > 0.) { vec3 f = sat(warm(c, fWarm)); f = sat(mix(vec3(lum(f)), f, 1.+fSat)); f = sat(con(f, fCon)); f = mix(f, mix(fDark, fLight, lum(f)), fTone); f = f*(1.-fFade*.22) + fFade*.14; c = mix(c, f, fAmt); }
  if (hid > 0.) c *= 1. - vec3(.5, .46, .4)*hid*clamp(2. - 2.*texture2D(rimTex, uv).r, 0., 1.);
  if (sky > 0.) { float s = sky*texture2D(skyTex, uv).r*(1. - m); c *= mix(vec3(1.), vec3(.361,.596,.839) + vec3(.502,.322,.133)*clamp(uv.y/bottom, 0., 1.), s); }
  if (vignette > 0.) { float r = length(o*2. - 1.); c = mix(c, vec3(.031,.02,.035), vignette*(r < .98 ? .32*max(0., (r - .45)/.53) : mix(.32, .95, min(1., (r - .98)/.44)))); }
  c = see > 0. ? texture2D(seeTex, uv).rgb : sat(c);
  if (showMask > 0.) c = mix(c, vec3(1., .25, .55), .5*texture2D(maskTex, uv).r);
  gl_FragColor = vec4(c, t.a);
}`;

export const LOOKS = [
  { id: 'none', name: 'Original' }, { id: 'vivid', name: 'Vivid', sat: .38, con: .3 }, { id: 'golden', name: 'Golden', warm: .5, sat: .12, con: .12 }, { id: 'cool', name: 'Cool', warm: -.42, con: .15 },
  { id: 'soft', name: 'Soft', sat: -.18, con: -.2, fade: .55, warm: .12 }, { id: 'film', name: 'Film', sat: -.1, con: .25, fade: .5, tone: .22, dark: [.05, .16, .2], light: [1, .93, .78] },
  { id: 'bw', name: 'Black & white', sat: -1, con: .25 }, { id: 'selenium', name: 'Selenium', sat: -1, con: .35, tone: 1, dark: [.09, .045, .1], light: [1, .965, .95] },
];
export const LINE = [[0, 0], [1, 1]];
export const NOMIX = Array.from({ length: 8 }, () => [0, 0, 0]);
const ADJ = ['bright', 'contrast', 'color', 'warmth', 'tint', 'shadows', 'highlights', 'detail', 'vignette', 'rescue', 'haze', 'blacks', 'whites', 'vibrance', 'clarity', 'sky'];
const ZONE = ['bright', 'contrast', 'color', 'warmth', 'detail'];

// A smooth line through the points that never overshoots them.
export function smooth(p) {
  const n = p.length, s = [], m = [];
  for (let i = 0; i < n - 1; i++) s.push((p[i + 1][1] - p[i][1]) / (p[i + 1][0] - p[i][0]));
  for (let i = 0; i < n; i++) m.push(i === 0 ? s[0] : i === n - 1 ? s[n - 2] : s[i - 1] * s[i] <= 0 ? 0 : 2 * s[i - 1] * s[i] / (s[i - 1] + s[i]));
  return (x) => {
    if (x <= p[0][0]) return p[0][1];
    if (x >= p[n - 1][0]) return p[n - 1][1];
    let i = 0; while (x > p[i + 1][0]) i++;
    const h = p[i + 1][0] - p[i][0], t = (x - p[i][0]) / h, a = 1 - t;
    return Math.min(1, Math.max(0, (1 + 2 * t) * a * a * p[i][1] + t * a * a * h * m[i] + t * t * (3 - 2 * t) * p[i + 1][1] - t * t * a * h * m[i + 1]));
  };
}

export class Engine {
  constructor(canvas) {
    this.canvas = canvas;
    const gl = this.gl = canvas.getContext('webgl', { premultipliedAlpha: false, antialias: false, depth: false, powerPreference: 'high-performance' });
    if (!gl) throw new Error('The photo editor could not start. Try updating your graphics driver.');
    const prog = gl.createProgram();
    for (const [type, code] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]]) {
      const s = gl.createShader(type); gl.shaderSource(s, code); gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
      gl.attachShader(prog, s);
    }
    gl.linkProgram(prog); gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const at = gl.getAttribLocation(prog, 'p'); gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
    this.loc = {}; this.u = (n) => (n in this.loc ? this.loc[n] : (this.loc[n] = gl.getUniformLocation(prog, n)));
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    ['tex', 'lut', 'softTex', 'maskTex', 'skyTex', 'rimTex', 'seeTex'].forEach((n, i) => {
      gl.uniform1i(this.u(n), i); gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
      for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE);
      for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.LINEAR);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.LUMINANCE, 1, 1, 0, gl.LUMINANCE, gl.UNSIGNED_BYTE, new Uint8Array(1));
    });
  }
  fill(slot, w, h, bytes, color) { const gl = this.gl, f = color ? gl.RGBA : gl.LUMINANCE; gl.activeTexture(gl.TEXTURE0 + slot); gl.texImage2D(gl.TEXTURE_2D, 0, f, w, h, 0, f, gl.UNSIGNED_BYTE, bytes); }
  photo(w, h, bytes) { this.w = w; this.h = h; this.fill(0, w, h, bytes, true); }
  soft(w, h, bytes) { this.fill(2, w, h, bytes); }
  mask(canvas) { const gl = this.gl; gl.activeTexture(gl.TEXTURE3); gl.texImage2D(gl.TEXTURE_2D, 0, gl.LUMINANCE, gl.LUMINANCE, gl.UNSIGNED_BYTE, canvas); }
  // a wide blur of the mark, for shading that follows its edge
  rim(canvas) { const gl = this.gl; gl.activeTexture(gl.TEXTURE5); gl.texImage2D(gl.TEXTURE_2D, 0, gl.LUMINANCE, gl.LUMINANCE, gl.UNSIGNED_BYTE, canvas); }
  // the strong contrast view; call with nothing to hand its memory back
  see(w = 1, h = 1, bytes = new Uint8Array(4)) { this.fill(6, w, h, bytes, true); }
  sky(w, h, bytes, bottom) { this.bottom = bottom; if (bytes.length) this.fill(4, w, h, bytes); else this.fill(4, 1, 1, new Uint8Array(1)); }
  size(w, h) { if (this.canvas.width !== w || this.canvas.height !== h) { this.canvas.width = w; this.canvas.height = h; } }
  // place: 3x3 matrix from finished picture (0..1) to photo (0..1)
  draw(st, place, { look = st.look, amount = st.amount, w = this.canvas.width, h = this.canvas.height, object = false, show = false, see = false } = {}) {
    const { gl, u } = this, q = (k, v) => gl.uniform1f(u(k), v);
    gl.viewport(0, this.canvas.height - h, w, h);
    gl.uniformMatrix3fv(u('place'), false, place);
    const r = Math.max(1, Math.max(this.w, this.h) / 2000); gl.uniform2f(u('px'), r / this.w, r / this.h);
    for (const k of ADJ) q(k, st.adj[k] / 100);
    q('bottom', this.bottom); q('zones', object ? 1 : 0); q('showMask', show ? 1 : 0); q('see', see ? 1 : 0); q('hidden', object ? (st.out || 0) / 100 : 0);
    gl.uniform1fv(u('obj[0]'), ZONE.map((k) => st.obj[k] / 100)); gl.uniform1fv(u('rest[0]'), ZONE.map((k) => st.rest[k] / 100));
    q('mixOnly', object && st.only ? 1 : 0); q('useMix', st.mix === NOMIX ? 0 : 1); if (st.mix !== NOMIX) gl.uniform3fv(u('mixer[0]'), st.mix.flat().map((v) => v / 100));
    q('useLut', st.curve === LINE ? 0 : 1);
    if (st.curve !== LINE && this.points !== st.curve) { this.points = st.curve; const f = smooth(st.curve); this.fill(1, 256, 1, Uint8Array.from({ length: 256 }, (_, i) => Math.round(f(i / 255) * 255))); }
    const f = LOOKS.find((l) => l.id === look) || LOOKS[0];
    q('fAmt', f.id === 'none' ? 0 : amount / 100); q('fSat', f.sat || 0); q('fCon', f.con || 0); q('fWarm', f.warm || 0); q('fFade', f.fade || 0); q('fTone', f.tone || 0);
    gl.uniform3fv(u('fDark'), f.dark || [0, 0, 0]); gl.uniform3fv(u('fLight'), f.light || [1, 1, 1]);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }
  read(w, h) { const gl = this.gl, b = new Uint8Array(w * h * 4); gl.readPixels(0, this.canvas.height - h, w, h, gl.RGBA, gl.UNSIGNED_BYTE, b); return b; }
  // Hand all graphics memory back when the editor closes.
  close() { this.gl.getExtension('WEBGL_lose_context')?.loseContext(); this.canvas.width = this.canvas.height = 1; }
}
