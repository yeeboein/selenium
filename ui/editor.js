import { BIN, PC, MAC, $, $$, esc, icon, toast, hush, ask, oops, bar, api } from './ui.js';
import { Engine, LOOKS, LINE, NOMIX, smooth } from './gl.js';

const ZERO = { bright: 0, contrast: 0, color: 0, warmth: 0, tint: 0, shadows: 0, highlights: 0, detail: 0, vignette: 0, rescue: 0, haze: 0, blacks: 0, whites: 0, vibrance: 0, clarity: 0, sky: 0 };
const FLAT = { bright: 0, contrast: 0, color: 0, warmth: 0, detail: 0 };
const FULL = { x: 0, y: 0, w: 1, h: 1 };
const START = { adj: ZERO, obj: FLAT, rest: FLAT, look: 'none', amount: 100, curve: LINE, mix: NOMIX, only: false, out: 0, turns: 0, flip: false, angle: 0, crop: FULL, fixes: [], shape: [] };
const TOOLS = [['looks', 'Auto'], ['light', 'Light'], ['color', 'Color'], ['detail', 'Detail'], ['object', 'Object'], ['retouch', 'Fix'], ['crop', 'Crop']];
// [setting, name, what it does in plain words, lowest value]
const LIGHT = [['rescue', 'Too-bright rescue', 'For photos that came out too white. Brings back color and detail.', 0], ['haze', 'Remove haze', 'Takes off the milky, washed-out layer.', 0], ['bright', 'Brightness', 'Makes the whole photo lighter or darker.'],
  ['contrast', 'Contrast', 'Pushes dark and bright further apart.'], ['highlights', 'Highlights', 'Only the bright parts, like clouds.'], ['shadows', 'Shadows', 'Only the dark parts, like under the wings.'], ['whites', 'Whites', 'How bright the very brightest bits are.'], ['blacks', 'Blacks', 'How dark the very darkest bits are.']];
const COLOR = [['vibrance', 'Boost dull colors', 'Lifts weak colors and leaves strong ones alone.'], ['color', 'Color', 'All colors, stronger or weaker.'], ['warmth', 'Warmth', 'Left is cold and blue. Right is warm and golden.'], ['tint', 'Tint', 'Fixes a green or pink cast.'], ['sky', 'Blue sky', 'Paints soft blue into sky that is blank white.', 0]];
const DETAIL = [['detail', 'Sharpness', 'Crisper edges. Left makes it softer.'], ['clarity', 'Clarity', 'Makes shapes and texture stand out.'], ['vignette', 'Dark edges', 'Darkens the corners so eyes go to the middle.', 0]];
const ZONES = [['bright', 'Brightness', 'Lighter or darker.'], ['contrast', 'Contrast', 'Pushes dark and bright further apart.'], ['color', 'Color', 'Stronger or weaker colors.'], ['warmth', 'Warmth', 'Left is colder. Right is warmer.'], ['detail', 'Sharpness', 'Crisper or softer.']];
const HUES = [['Red', '#e5484d'], ['Orange', '#f0883e'], ['Yellow', '#f2d13d'], ['Green', '#46b35c'], ['Teal', '#2fb7b2'], ['Blue', '#3f74e0'], ['Purple', '#8a5cd8'], ['Pink', '#e0569f']];
const SHAPES = [['free', 'Free'], ['orig', 'Original'], ['1', 'Square'], ['0.8', '4:5 post'], ['0.5625', '9:16 story'], ['1.7777778', '16:9 wide'], ['1.5', '3:2'], ['1.3333333', '4:3'], ['0.6666667', '2:3']];
let gl = null, E = null, opening = 0;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const dirty = () => E.hist[E.hi] !== E.saved;
const same = (a, b) => Object.keys(a).every((k) => a[k] === b[k]);

/* ---------- open and leave ---------- */
export async function openEditor(photo, back) {
  const ticket = ++opening;
  E = null;
  $('#view').innerHTML = '<div class="loading">Opening your photo…</div>';
  bar({ back: 'Back', onBack: () => { opening++; back(); }, where: `<b>${esc(photo.name)}</b>` });
  let info, b, at;
  try {
    const buf = await api.openPhoto(photo.path), n = new DataView(buf).getUint32(0, true);
    info = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n))); b = new Uint8Array(buf); at = 4 + n;
  } catch { if (ticket === opening) { back(); toast(`${photo.name} could not be opened. The file may be damaged.`); } return; }
  if (ticket !== opening) return;
  const { sw, sh, soft } = info, px = b.subarray(at, at += sw * sh * 4), softPx = b.subarray(at, at += soft[0] * soft[1]), skyPx = b.subarray(at);
  E = { photo, back, W: info.w, H: info.h, sw, sh, info, st: START, hist: [START], hi: 0, saved: START, replaced: null, tool: 'looks', zoom: 1, shape: 'free', fix: 'spot', mark: 'smart', turn: -1, part: 'obj', snap: true,
    size: { retouch: 5, object: 4 }, hue: 5, open: {}, styles: null, live: null, compare: false, mask: null, fixed: START.fixes };
  api.setDirty(false);
  const me = E; api.hasBin(photo.dir).then((b) => { me.bin = b; });
  layout();
  try { gl = new Engine($('#cv')); } catch (e) { E = null; back(); return oops(e); }
  gl.photo(sw, sh, px); gl.soft(soft[0], soft[1], softPx); gl.sky(sw, sh, skyPx, info.bottom);
  pick('looks'); tools();
  loadStyles().then(() => { if (E === me && E.tool === 'looks' && !E.browse) fillStyles(); }).catch(oops);
}
export async function leaveEditor() {
  if (!E || !dirty()) return true;
  return (await ask('Leave without saving?', 'Your edits to this photo will be lost.', [{ id: 'stay', label: 'Keep editing', main: true }, { id: 'go', label: 'Leave without saving' }])) === 'go';
}
export function shutEditor() { if (!E) return; watcher?.disconnect(); watcher = null; for (const c of [...spare, ...$$('canvas')]) c.width = c.height = 1; spare = []; gl?.close(); gl = null; E = null; api.closePhoto(); api.setDirty(false); }
async function exit() {
  if (E.busy || !(await leaveEditor())) return;
  const { back, replaced } = E;
  shutEditor(); back(replaced);
}

/* ---------- history ---------- */
const set = (change) => { if (E.see) seeing(false); E.st = { ...E.st, ...change }; draw(); };
function commit(change) {
  if (change) E.st = { ...E.st, ...change };
  if (E.st === E.hist[E.hi]) return;
  hush();
  E.hist.length = E.hi + 1; E.hist.push(E.st);
  if (E.hist.length > 80) E.hist.shift();
  E.hi = E.hist.length - 1;
  tools(); draw();
}
async function travel(d) {
  const n = E.hi + d;
  if (n < 0 || n >= E.hist.length || E.busy) return;
  hush();
  E.hi = n; E.st = E.hist[n];
  paintMask(); tools(); panel(); draw(); ants();
  await syncFixes();
}
function tools() { $('#undo').disabled = E.hi === 0; $('#redo').disabled = E.hi === E.hist.length - 1; api.setDirty(dirty()); }
// Rust repairs the pixels and sends the preview back.
async function syncFixes(list = E.st.fixes) {
  const me = E;
  if (list === me.fixed) return;
  me.fixed = list;
  const px = new Uint8Array(await api.setFixes(list));
  if (E !== me || me.fixed !== list) return;
  gl.photo(me.sw, me.sh, px); draw();
}

/* ---------- geometry ---------- */
function geo(st = E.st, uncropped = E.tool === 'crop') {
  const { W, H } = E, side = st.turns % 2, RW = side ? H : W, RH = side ? W : H, a = Math.abs(st.angle) * Math.PI / 180;
  const s = Math.cos(a) + Math.sin(a) * Math.max(RW / RH, RH / RW), c = uncropped ? FULL : st.crop;
  const m = new DOMMatrix().translate(-c.x * RW, -c.y * RH).translate(RW / 2, RH / 2).rotate(st.turns * 90 + st.angle).scale(st.flip ? -s : s, s).translate(-W / 2, -H / 2);
  return { m, w: Math.max(1, Math.round(c.w * RW)), h: Math.max(1, Math.round(c.h * RH)), RW, RH, s };
}
function placeOf(g) { const i = g.m.inverse(), { W, H } = E; return new Float32Array([i.a * g.w / W, i.b * g.w / H, 0, i.c * g.h / W, i.d * g.h / H, 0, i.e / W, i.f / H, 1]); }

/* ---------- drawing ---------- */
let queued = false, idle;
function draw() {
  if (queued) return;
  queued = true;
  requestAnimationFrame(() => { queued = false; if (E && gl) paint(); });
}
function paint() {
  const g = geo(), room = E.room, fit = Math.min((room[0] - 56) / g.w, (room[1] - 56) / g.h, 1.5), css = fit * E.zoom;
  if (css !== E.css || g.w !== E.gw || g.h !== E.gh) {
    E.css = css; E.gw = g.w; E.gh = g.h;
    const sheet = $('#sheet'); sheet.style.width = `${g.w * css}px`; sheet.style.height = `${g.h * css}px`; $('#over').setAttribute('viewBox', `0 0 ${g.w} ${g.h}`);
    $('#pct').textContent = `${Math.round(E.zoom * 100)}%`;
    const k = Math.min(css * devicePixelRatio, 2600 / Math.max(g.w, g.h)); gl.size(Math.max(1, Math.round(g.w * k)), Math.max(1, Math.round(g.h * k)));
  }
  E.place = placeOf(g);
  if (E.st.out) rim();
  if (E.compare) gl.draw({ ...START }, E.place);
  else gl.draw(E.st, E.place, { object: E.st.shape.length > 0, show: E.tool === 'object' && !quiet(), see: E.seen });
  $('#over').classList.toggle('off', E.compare);
  if (E.tool === 'crop') frameBox();
  if (E.tool === 'light') { clearTimeout(idle); idle = setTimeout(histogram, 120); }
}
function setZoom(z) {
  const sc = $('#scroll'), fx = (sc.scrollLeft + sc.clientWidth / 2) / sc.scrollWidth, fy = (sc.scrollTop + sc.clientHeight / 2) / sc.scrollHeight;
  E.zoom = clamp(z, 1, 8); paint();
  sc.scrollLeft = fx * sc.scrollWidth - sc.clientWidth / 2; sc.scrollTop = fy * sc.scrollHeight - sc.clientHeight / 2;
}
function layout() {
  bar({ back: 'Back', onBack: exit, where: `<b>${esc(E.photo.name)}</b>`,
    tools: `<button class="ghost" id="undo" title="Undo (${MAC ? '⌘Z' : 'Ctrl+Z'})">${icon('undo')}Undo</button><button class="ghost" id="redo" title="Redo (${MAC ? '⇧⌘Z' : 'Ctrl+Y'})" aria-label="Redo">${icon('redo')}</button><button class="ghost" id="cmp">${icon('eye')}Hold to see before</button><button class="primary" id="save">${icon('save')}Save</button>` });
  $('#view').innerHTML = `<div class="editor">
    <nav class="rail">${TOOLS.map(([id, n]) => `<button data-tool="${id}">${icon(id === 'looks' ? 'wand' : id)}${n}</button>`).join('')}<button id="seeFinal">${icon('eye')}Final</button></nav>
    <div class="stage"><div class="scroll" id="scroll"><div class="sheet" id="sheet"><canvas id="cv"></canvas><svg id="over" preserveAspectRatio="none"></svg><div class="frame" id="frame" hidden></div><div class="brush" id="brush"></div></div></div>
      <div class="zoom"><button id="zo" aria-label="Zoom out">${icon('minus')}</button><button id="pct" title="Fit to screen">100%</button><button id="zi" aria-label="Zoom in">${icon('plus')}</button></div></div>
    <aside class="panel" id="panel"></aside></div>`;
  const stage = $('.stage'); E.room = [stage.clientWidth, stage.clientHeight];
  $('#undo').onclick = () => travel(-1); $('#redo').onclick = () => travel(1); $('#save').onclick = save;
  const cmp = $('#cmp'), look = (on) => { if (E && E.compare !== on) { E.compare = on; syncFixes(on ? START.fixes : E.st.fixes); draw(); } };
  cmp.onpointerdown = (e) => { cmp.setPointerCapture(e.pointerId); look(true); };
  cmp.onpointerup = cmp.onpointercancel = cmp.onblur = () => look(false);
  cmp.onkeydown = (e) => { if (e.key === ' ' || e.key === 'Enter') look(true); };
  cmp.onkeyup = () => look(false);
  $('#zi').onclick = () => setZoom(E.zoom * 1.4); $('#zo').onclick = () => setZoom(E.zoom / 1.4); $('#pct').onclick = () => setZoom(1);
  $('#scroll').addEventListener('wheel', (e) => { if (e.ctrlKey) { e.preventDefault(); setZoom(E.zoom * Math.exp(-e.deltaY / 400)); } }, { passive: false });
  $$('[data-tool]').forEach((b) => { b.onclick = () => pick(b.dataset.tool); });
  new ResizeObserver(() => { if (E) { E.room = [stage.clientWidth, stage.clientHeight]; draw(); } }).observe(stage);
  $('#seeFinal').onclick = finalView;
  stageInput(); frameInput();
}
function pick(tool) {
  hush(); if (E.see) seeing(false);
  E.tool = tool; E.live = null; E.picking = false; $('#cv').style.cursor = ''; over('');
  if (tool === 'crop') E.zoom = 1;
  $$('[data-tool]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.tool === tool));
  $('#frame').hidden = tool !== 'crop'; $('#brush').style.display = 'none';
  panel(); draw(); ants();
}

/* ---------- pick a color from the photo ---------- */
function dropping() {
  $('#cv').style.cursor = E.picking ? 'crosshair' : '';
  const b = $('#dropper'); if (b) { b.setAttribute('aria-pressed', !!E.picking); b.lastChild.textContent = E.picking ? 'Now click a color on the photo' : 'Pick it from the photo'; }
}
function takeColor(x, y) {
  // Look at the color as it is just before the single-color changes.
  gl.draw({ ...E.st, mix: NOMIX, curve: LINE, look: 'none', adj: { ...E.st.adj, sky: 0, vignette: 0 } }, E.place, { object: E.st.shape.length > 0 });
  const c = gl.canvas, g = gl.gl, px = new Uint8Array(100); g.readPixels(clamp(Math.round(x * c.width) - 2, 0, c.width - 5), clamp(Math.round((1 - y) * c.height) - 2, 0, c.height - 5), 5, 5, g.RGBA, g.UNSIGNED_BYTE, px);
  paint(); E.picking = false;
  const [r, gr, b] = [0, 1, 2].map((k) => { let s = 0; for (let i = k; i < 100; i += 4) s += px[i]; return s / 25; }), top = Math.max(r, gr, b), d = top - Math.min(r, gr, b);
  if (d < 14) { dropping(); return toast('That spot is white, grey or black. Pick one with color.'); }
  const h = ((top === r ? (gr - b) / d + 6 : top === gr ? (b - r) / d + 2 : (r - gr) / d + 4) % 6) * 60, at = [0, 30, 60, 120, 180, 225, 275, 320], far = (i) => Math.min(Math.abs(h - at[i]), 360 - Math.abs(h - at[i]));
  E.hue = at.map((_, i) => i).sort((i, j) => far(i) - far(j))[0]; E.open.mix = true; panel(); toast(`That is ${HUES[E.hue][0].toLowerCase()}. Now move its sliders.`);
}

/* ---------- side panel ---------- */
const slider = (id, name, value, min = -100, max = 100, step = 1, note = '') => `<div class="slider"><label for="${id}">${name}</label><output id="${id}-n">${value}</output><button class="back0" data-zero="${id}" title="Reset ${name.toLowerCase()}" aria-label="Reset ${name.toLowerCase()}" ${value ? '' : 'disabled'}>${icon('turnL')}</button><input type="range" id="${id}" min="${min}" max="${max}" step="${step}" value="${value}">${note ? `<small>${note}</small>` : ''}</div>`;
const chips = (attr, list, now, cls = '') => `<div class="chips ${cls}">${list.map(([v, n]) => `<button data-${attr}="${v}" aria-pressed="${v === now}">${n}</button>`).join('')}</div>`;
const onChip = (attr, fn) => $$(`[data-${attr}]`, $('#panel')).forEach((b) => { b.onclick = () => fn(b.dataset[attr]); });
// zero: what the reset button returns to; leave out for brush sizes, which have no reset
function onSlide(id, live, done, zero = 0) {
  const el = $(`#${id}`), out = $(`#${id}-n`), back = $(`[data-zero="${id}"]`);
  el.oninput = () => { out.textContent = el.value; back.disabled = +el.value === zero; live(+el.value); };
  el.onchange = () => done?.();
  back.disabled = +el.value === zero;
  back.onclick = el.ondblclick = () => { if (+el.value === zero) return; el.value = zero; el.oninput(); el.onchange(); };
}
function group(title, hint, list, key, before = '', after = '') {
  $('#panel').innerHTML = `<h2>${title}</h2>${hint ? `<p class="hint">${hint}</p>` : ''}${before}${list.map(([k, n, note, min]) => slider(k, n, E.st[key][k], min, 100, 1, note)).join('')}${after}<button class="quiet wide" id="zero">Reset all of these</button>`;
  for (const [k] of list) onSlide(k, (v) => set({ [key]: { ...E.st[key], [k]: v } }), () => { commit(); if (k === 'sky' && E.st.adj.sky && !E.info.sky) toast('This sky already has some color, so there is no blank white to fill. Try Too-bright rescue under Light.'); });
  $$('details[data-open]').forEach((d) => { d.ontoggle = () => { E.open[d.dataset.open] = d.open; }; });
  $('#zero').onclick = () => { const v = { ...E.st[key] }; for (const [k] of list) v[k] = 0; commit({ [key]: v, ...(title === 'Light' ? { curve: LINE } : title === 'Color' ? { mix: NOMIX } : {}) }); panel(); };
}
// Small pictures are drawn in a corner of the main canvas and copied out before anyone sees them.
function thumbs(list) {
  const w = 240, h = 180, cw = gl.canvas.width, ch = gl.canvas.height, full = Math.min(E.sw, E.sh * 4 / 3), u = full / E.sw, v = full * 0.75 / E.sh;
  gl.size(w, h); // copying from a full-size surface would leave a big temporary copy behind for every preview
  const place = new Float32Array([u, 0, 0, 0, v, 0, (1 - u) / 2, (1 - v) / 2, 1]);
  for (const [canvas, st] of list) { gl.draw(st, place, { w, h, object: E.st.shape.length > 0 }); canvas.getContext('2d').drawImage(gl.canvas, 0, 0, w, h, 0, 0, w, h); }
  gl.size(cw, ch);
  paint();
}
const tile = (attr, id, name, on) => `<button data-${attr}="${id}" aria-pressed="${on}"><canvas width="240" height="180"></canvas>${esc(name)}</button>`;
const styled = (s) => ({ adj: s.adj, look: s.look, amount: s.amount, curve: s.curve, mix: s.mix, only: false });
// Favorites are remembered by name and worked out again for each photo.
const favs = { get: () => { try { return JSON.parse(localStorage.getItem('favs')) || ['shamrock-blue']; } catch { return ['shamrock-blue']; } }, put: (l) => localStorage.setItem('favs', JSON.stringify(l)) };
// Styles the user made. They are kept as changes from the automatic fix, so they suit brighter and darker photos too.
const mine = {
  get: () => { try { return JSON.parse(localStorage.getItem('mine')) || []; } catch { return []; } },
  put: (l) => localStorage.setItem('mine', JSON.stringify(l)),
  fit: ({ add, ...s }) => ({ ...s, group: 'Mine', adj: Object.fromEntries(Object.keys(ZERO).map((k) => [k, clamp(Math.round((E.info.auto[k] || 0) + (add[k] || 0)), ['rescue', 'haze', 'vignette', 'sky'].includes(k) ? 0 : -100, 100)])), curve: s.curve || LINE, mix: s.mix || NOMIX }),
};
async function keepStyle() {
  const d = $('#dlg'), st = E.st, me = E;
  d.innerHTML = '<h2>Save my edit as a style</h2><p>It goes in your favorites, ready for your next photo.</p><label class="nameLabel" for="newName">Name</label><input id="newName" type="text" maxlength="40" spellcheck="false" autocomplete="off"><div class="btns"><button class="primary" id="keepIt" disabled>Save style</button><button class="quiet" id="noKeep">Cancel</button></div>';
  const box = $('#newName'), go = () => {
    const name = box.value.trim(); if (!name) return;
    const s = { id: `mine-${Date.now()}`, name, add: Object.fromEntries(Object.keys(ZERO).map((k) => [k, st.adj[k] - (me.info.auto[k] || 0)])), look: st.look, amount: st.amount, curve: st.curve === LINE ? null : st.curve, mix: st.mix === NOMIX ? null : st.mix };
    mine.put([...mine.get(), s]); favs.put([...favs.get(), s.id]); d.close();
    loadStyles().then(() => { me.styles.push(mine.fit(s)); if (E === me && E.tool === 'looks') panel(); toast(`${name} is in your favorites`); });
  };
  box.oninput = () => { $('#keepIt').disabled = !box.value.trim(); };
  box.onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); go(); } };
  d.onclick = null; d.onclose = () => { d.innerHTML = ''; };
  $('#keepIt').onclick = go; $('#noKeep').onclick = () => d.close();
  d.showModal(); box.focus();
}
// A "Try it" button was pressed in the Guides window.
export async function guideTry({ style, tool, hue, mix }) {
  if (!E || E.busy) return toast('Open a photo to edit first, then press it again.');
  const me = E;
  if (style) {
    const s = (await loadStyles()).find((x) => x.id === style);
    if (!s || E !== me) return;
    commit(styled(s)); if (E.tool !== 'looks') pick('looks'); else panel();
    return toast(`${s.name} is on your photo`, 'Undo', () => E && travel(-1));
  }
  if (hue !== undefined) { E.hue = hue; E.open.mix = true; }
  if (mix) commit({ mix: E.st.mix.map((v, i) => (i === hue ? mix : v)) });
  if (tool) pick(tool);
  if (hue !== undefined) $('[data-open=mix]').scrollIntoView();
  if (mix) toast(`${HUES[hue][0]} changed on your photo`, 'Undo', () => E && travel(-1));
}
async function loadStyles() {
  const me = E;
  const list = await (me.loading ||= api.autoStyle());
  me.styles ||= list.map((s) => ({ ...s, curve: s.curve.length === 2 ? LINE : s.curve, mix: s.mix.flat().some(Boolean) ? s.mix : NOMIX })).concat(mine.get().map(mine.fit));
  return me.styles;
}
let watcher = null, spare = [];
// Only the styles you can see are drawn, with a small set of canvases that move along as you scroll.
function lendCanvas() { const c = spare.pop(); if (c) return c; const n = document.createElement('canvas'); n.width = 240; n.height = 180; return n; }
function fillStyles() {
  const box = $('#styles'), liked = favs.get();
  if (!box || !E.styles) return;
  const all = E.styles.map((s, i) => [s, i]), pool = !E.browse || E.only === 'fav' ? all.filter(([s]) => liked.includes(s.id)).sort((a, b) => liked.indexOf(b[0].id) - liked.indexOf(a[0].id)) : all, list = E.browse && E.mood ? pool.filter(([s]) => s.group === E.mood) : pool;
  const on = (s) => E.st.adj === s.adj && E.st.look === s.look;
  spare.push(...$$('canvas', box));
  box.innerHTML = list.map(([s, i]) => `<div class="styleTile" data-style="${i}"><button class="pick" aria-pressed="${on(s)}"><i class="slot"></i><span>${esc(s.name)}</span></button><button class="star" aria-pressed="${liked.includes(s.id)}" title="Favorite" aria-label="Favorite ${esc(s.name)}">${icon('star')}</button></div>`).join('') || `<p class="hint">${E.mood && E.browse ? 'None here.' : 'Tap the star on a style to keep it here.'}</p>`;
  const count = $('[data-only=fav]'); if (count) count.textContent = `Favorites (${liked.length})`;
  watcher?.disconnect();
  watcher = new IntersectionObserver((seen) => {
    if (!E || !gl || !box.isConnected) return;
    const show = [];
    for (const { target, isIntersecting } of seen) { const c = $('canvas', target); if (!isIntersecting && c) { $('.slot', target).replaceChildren(); spare.push(c); } }
    for (const { target, isIntersecting } of seen) if (isIntersecting && !$('canvas', target)) { const c = lendCanvas(); $('.slot', target).append(c); show.push([c, { ...E.st, ...styled(E.styles[target.dataset.style]) }]); }
    if (show.length) thumbs(show);
  }, { root: $('#panel'), rootMargin: '150px' });
  $$('.styleTile', box).forEach((t) => watcher.observe(t));
  box.onclick = async (e) => {
    const t = e.target.closest('.styleTile');
    if (!t) return;
    const s = E.styles[t.dataset.style], star = e.target.closest('.star');
    if (!star) { commit(styled(s)); $$('.pick', box).forEach((b) => b.setAttribute('aria-pressed', b.parentElement === t)); return; }
    const now = favs.get(), had = now.includes(s.id);
    if (had && s.group === 'Mine') { // it lives nowhere else, so ask first
      if ((await ask(`Delete “${s.name}”?`, 'You made this style, so it will be gone for good.', [{ id: 'no', label: 'Keep it', main: true }, { id: 'yes', label: 'Delete style' }])) !== 'yes') return;
      mine.put(mine.get().filter((m) => m.id !== s.id)); favs.put(now.filter((id) => id !== s.id)); E.styles = E.styles.filter((m) => m !== s); return panel();
    }
    favs.put(had ? now.filter((id) => id !== s.id) : [...now, s.id]);
    toast(had ? `${s.name} is no longer a favorite` : `${s.name} added to your favorites`);
    if (!E.browse || E.only === 'fav') fillStyles(); else { star.setAttribute('aria-pressed', !had); $('[data-only=fav]').textContent = `Favorites (${favs.get().length})`; }
  };
}

const PANELS = {
  looks() {
    const st = E.st, { washed, white, bias } = E.info;
    $('#panel').innerHTML = `<h2>Auto</h2>${washed ? `<p class="notice"><b>This photo is too bright.</b> ${white > 0.25 ? 'Blank white sky has no detail left, but Selenium can add soft blue.' : 'Either button below should bring it back.'}${bias >= 1 ? ` Your camera’s brightness dial was at +${+bias.toFixed(1)}. Set it back to 0 next time.` : ''}</p>` : ''}
      <button class="primary wide" id="style">${icon('wand')}Style it for me</button><p class="hint under">Picks the best looking style, then shows you hundreds more to choose from.</p>
      <button class="quiet wide" id="auto">Just fix the light</button>
      ${E.browse ? '' : '<h3>Your favorites</h3><div class="looks" id="styles"></div>'}<button class="quiet wide" id="keepStyle">${icon('star')}Save my edit as a style</button><details class="pro" ${E.open.looks ?? !E.browse ? 'open' : ''} data-open="looks"><summary>Simple looks</summary><div class="looks">${LOOKS.map((l) => tile('look', l.id, l.name, l.id === st.look)).join('')}</div>${st.look !== 'none' ? slider('amount', 'Strength', st.amount, 0, 100, 1, 'How much of the look to use.') : ''}</details>
      ${E.browse ? `<h3>${E.styles.length} styles, best first</h3>${chips('only', [['all', 'All styles'], ['fav', 'Favorites']], E.only, 'two')}<select id="mood" aria-label="Color mood"><option value="">Every color mood</option>${[...new Set(['Planes', ...(mine.get().length ? ['Mine'] : []), ...E.styles.map((s) => s.group).sort()])].map((g) => `<option ${g === E.mood ? 'selected' : ''}>${g}</option>`).join('')}</select><div class="looks" id="styles"></div>` : ''}`;
    $('#keepStyle').onclick = keepStyle;
    fillStyles();
    $$('details[data-open]').forEach((d) => { d.ontoggle = () => { E.open[d.dataset.open] = d.open; }; });
    if (E.browse) { onChip('only', (v) => { E.only = v; $$('[data-only]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.only === v)); fillStyles(); }); $('#mood').onchange = (e) => { E.mood = e.target.value; fillStyles(); }; }
    thumbs($$('[data-look] canvas').map((c) => [c, { ...st, look: c.parentElement.dataset.look, amount: 100 }]));
    onChip('look', (look) => { commit({ look, amount: 100 }); panel(); });
    if (st.look !== 'none') onSlide('amount', (v) => set({ amount: v }), () => commit(), 100);
    $('#style').onclick = async () => {
      const b = $('#style'), me = E; b.disabled = true; b.textContent = 'Trying versions…';
      try { const s = await loadStyles(); if (E !== me) return; Object.assign(E, { browse: true, only: 'all', mood: '' }); commit(styled(s[0])); if (E.tool === 'looks') panel(); toast(`Picked “${s[0].name}”. Scroll down for ${s.length - 1} more.`, 'Undo', () => E && travel(-1)); } catch (e) { oops(e); if (E === me && E.tool === 'looks') panel(); }
    };
    $('#auto').onclick = () => { const adj = { ...E.info.auto, sky: st.adj.sky, vignette: st.adj.vignette }; if (same(adj, st.adj)) return toast('The light is already fixed.'); commit({ adj }); panel(); toast('Done. Fine-tune it under Light.', 'Undo', () => E && travel(-1)); };
  },
  light() {
    group('Light', '', LIGHT, 'adj', '<canvas id="hist" width="272" height="70" aria-hidden="true"></canvas><p class="hint">Dark parts are on the left, bright parts on the right.</p>',
      `<details class="pro" ${E.open.curve ? 'open' : ''} data-open="curve"><summary>Curve</summary><p class="hint">Click the line to add a dot. Drag it down to darken, up to brighten. The left side changes the dark parts and the right side changes the bright parts. Double-click a dot to remove it.</p>
        <canvas id="curve" width="272" height="200"></canvas>${chips('curve', [['line', 'Straight'], ['pop', 'Pop'], ['down', 'Darker']], '')}</details>`);
    curveInput();
  },
  color() {
    const i = E.hue, m = E.st.mix[i], n = HUES[i][0];
    group('Color', '', COLOR, 'adj', '', `<details class="pro" ${E.open.mix ? 'open' : ''} data-open="mix"><summary>One color at a time</summary><p class="hint">Pick a color, like the blue of a plane’s tail. Only that color changes.</p>
      <button class="quiet wide" id="dropper" aria-pressed="false">${icon('drop')}Pick it from the photo</button>
      <div class="swatches">${HUES.map(([name, c], k) => `<button data-hue="${k}" title="${name}" aria-label="${name}" aria-pressed="${k === i}" style="background:${c}"></button>`).join('')}</div>
      ${slider('m1', `${n} strength`, m[1], -100, 100, 1, 'Right makes it richer. Left turns it grey.')}${slider('m2', `${n} brightness`, m[2], -100, 100, 1, 'Left makes it deeper.')}${slider('m0', `${n} shift`, m[0], -100, 100, 1, 'Nudges it toward the colors next to it.')}${E.st.shape.length ? `<label class="check"><input type="checkbox" id="only" ${E.st.only ? 'checked' : ''}> Only on the object I marked</label>` : '<p class="hint">Changing the sky by accident? Mark the plane with Object first, then you can change only the plane.</p>'}</details>`);
    $('#dropper').onclick = () => { E.picking = !E.picking; dropping(); };
    if ($('#only')) $('#only').onchange = (e) => commit({ only: e.target.checked });
    onChip('hue', (k) => { E.hue = +k; panel(); });
    for (const k of [0, 1, 2]) onSlide(`m${k}`, (v) => set({ mix: E.st.mix.map((x, j) => (j === i ? x.map((y, z) => (z === k ? v : y)) : x)) }), () => commit());
  },
  detail() { group('Detail', '', DETAIL, 'adj'); },
  object() {
    const has = E.st.shape.length > 0, brush = E.mark !== 'lasso';
    const head = `<button class="primary wide" id="find">${icon('wand')}${E.turn < 0 ? 'Find it for me' : 'Try another'}</button><p class="hint">Marks the main thing in your photo, like the plane. Then you can change it on its own, and Blue sky goes around it.</p><h3>Or mark it yourself</h3>
      ${chips('mark', [['smart', 'Smart brush'], ['lasso', 'Outline'], ['paint', 'Paint'], ['rub', 'Rub out']], E.mark, 'two')}<p class="hint under">${{ smart: 'Paint roughly over it. The mark fills out to the edges by itself.', lasso: 'Draw a loop around the whole thing. It closes by itself.', paint: 'Paint over parts that were missed.', rub: 'Rub out parts that should not be marked.' }[E.mark]}</p>
      ${brush ? slider('size', 'Brush size', E.size.object, 0.5, 20, 0.5) : `<label class="check"><input type="checkbox" id="snap" ${E.snap ? 'checked' : ''}> Pull the line onto edges it can see</label>`}
      <h3>Something hiding in the sky?</h3><button class="quiet wide" id="see" aria-pressed="${!!E.see}">${icon('eye')}${E.see ? 'Back to normal view' : 'Show hidden parts'}</button><p class="hint under">${SEE[+!!E.see]}</p>
      ${has ? slider('out', 'Bring it out', E.st.out, 0, 100, 1, 'Adds soft shading so a white plane shows up in a white sky.') : ''}
      ${has ? `<label class="check"><input type="checkbox" id="ants" ${quiet() ? 'checked' : ''}> Hide selection markers</label><p class="hint">Takes away the pink and shows a moving checkered line instead.</p><button class="quiet wide" id="unmark">${icon('bin')}Clear the mark</button><h3>Change only</h3>${chips('part', [['obj', 'The object'], ['rest', 'Everything else']], E.part, 'two')}<div class="gap"></div>` : ''}`;
    if (has) group('Object', '', ZONES, E.part, head); else $('#panel').innerHTML = `<h2>Object</h2>${head}`;
    $('#find').onclick = findIt; $('#see').onclick = () => { seeing(!E.see); };
    if (has) onSlide('out', (v) => set({ out: v }), () => commit());
    onChip('mark', (v) => { E.mark = v; $('#brush').style.display = 'none'; panel(); });
    onChip('part', (v) => { E.part = v; panel(); });
    if (brush) onSlide('size', (v) => { E.size.object = v; }, null, 4); else $('#snap').onchange = (e) => { E.snap = e.target.checked; };
    if (has) { $('#ants').onchange = (e) => { localStorage.setItem('ants', e.target.checked ? '1' : ''); draw(); ants(); }; $('#unmark').onclick = () => { E.turn = -1; commit({ shape: [], obj: FLAT, rest: FLAT, out: 0 }); paintMask(); panel(); ants(); }; }
  },
  retouch() {
    const spot = E.fix === 'spot';
    $('#panel').innerHTML = `<h2>Fix</h2>${chips('fix', [['spot', 'Remove a spot'], ['blur', 'Blur']], E.fix, 'two')}<p class="hint under">${spot ? 'Click a blemish, speck or small object and it blends away. Make the circle a little bigger than the spot.' : 'Paint over a face, a number plate or anything private.'}</p>${slider('size', 'Brush size', E.size.retouch, 0.5, 25, 0.5)}`;
    onChip('fix', (v) => { E.fix = v; panel(); });
    onSlide('size', (v) => { E.size.retouch = v; }, null, 5);
  },
  crop() {
    $('#panel').innerHTML = `<h2>Crop</h2><p class="hint">Drag the corners on the photo.</p>
      <div class="chips two"><button id="tl">${icon('turnL')}Turn left</button><button id="tr">${icon('turnR')}Turn right</button><button id="mir">${icon('flip')}Mirror</button><button id="unc">${icon('undo')}Reset</button></div>
      <h3>Straighten</h3>${slider('angle', 'Tilt', E.st.angle, -30, 30, 0.5)}<h3>Shape</h3>${chips('shape', SHAPES, E.shape)}<div class="gap"></div><button class="primary wide" id="final">${icon('eye')}See final image</button>`;
    $('#final').onclick = finalView;
    const turn = () => {
      const c = E.st.crop;
      return { turns: (E.st.turns + 1) % 4, crop: { x: 1 - c.y - c.h, y: c.x, w: c.h, h: c.w } };
    };
    const spin = (n) => { for (let i = 0; i < n; i++) E.st = { ...E.st, ...turn() }; if (E.shape !== 'free') E.st = { ...E.st, crop: shaped(E.shape) }; commit(); draw(); };
    $('#tr').onclick = () => spin(1);
    $('#tl').onclick = () => spin(3);
    $('#mir').onclick = () => { const s = E.st, c = s.crop; commit({ flip: !s.flip, turns: (4 - s.turns) % 4, angle: -s.angle, crop: { ...c, x: 1 - c.x - c.w } }); panel(); };
    $('#unc').onclick = () => { E.shape = 'free'; const s = E.st; if (s.turns || s.flip || s.angle || s.crop !== FULL) commit({ turns: 0, flip: false, angle: 0, crop: FULL }); panel(); };
    onSlide('angle', (v) => set({ angle: v }), () => commit());
    onChip('shape', (v) => { E.shape = v; if (v !== 'free') commit({ crop: shaped(v) }); panel(); });
  },
};
const panel = () => { const p = $('#panel'), y = p.dataset.t === E.tool ? p.scrollTop : 0; PANELS[E.tool](); p.dataset.t = E.tool; p.scrollTop = y; };

/* ---------- histogram and curve ---------- */
function histogram() {
  const h = $('#hist');
  if (!h || !E || !gl) return;
  const w = Math.min(128, gl.canvas.width), t = Math.min(96, gl.canvas.height);
  gl.draw(E.st, E.place, { w, h: t, object: E.st.shape.length > 0 });
  const d = gl.read(w, t), n = new Array(64).fill(0);
  gl.draw(E.compare ? START : E.st, E.place, { object: E.st.shape.length > 0 });
  for (let i = 0; i < d.length; i += 4) n[Math.min(63, (d[i] * 0.2126 + d[i + 1] * 0.7152 + d[i + 2] * 0.0722) >> 2)]++;
  const g = h.getContext('2d'), top = Math.max(...n.slice(1, 63), 1);
  g.clearRect(0, 0, 272, 70); g.fillStyle = '#6ea8ff';
  n.forEach((v, i) => { const y = Math.min(68, v / top * 62); g.fillRect(i * 4.25, 70 - y, 3.4, y); });
}
function drawCurve() {
  const c = $('#curve');
  if (!c) return;
  const g = c.getContext('2d'), f = smooth(E.st.curve);
  g.clearRect(0, 0, 272, 200); g.strokeStyle = '#2d3a52'; g.lineWidth = 1; g.beginPath();
  for (let i = 1; i < 4; i++) { g.moveTo(68 * i, 0); g.lineTo(68 * i, 200); g.moveTo(0, 50 * i); g.lineTo(272, 50 * i); }
  g.moveTo(0, 200); g.lineTo(272, 0); g.stroke();
  g.strokeStyle = '#f1f6ff'; g.lineWidth = 2.5; g.beginPath();
  for (let i = 0; i <= 272; i += 2) g.lineTo(i, 200 - f(i / 272) * 200);
  g.stroke(); g.fillStyle = '#6ea8ff';
  for (const [x, y] of E.st.curve) { g.beginPath(); g.arc(clamp(x * 272, 6, 266), clamp(200 - y * 200, 6, 194), 6, 0, 7); g.fill(); }
}
function curveInput() {
  const c = $('#curve');
  drawCurve();
  let hold = -1;
  const at = (e) => { const b = c.getBoundingClientRect(); return [clamp((e.clientX - b.left) / b.width, 0, 1), clamp(1 - (e.clientY - b.top) / b.height, 0, 1)]; };
  const near = ([x, y]) => E.st.curve.findIndex((p) => Math.hypot((p[0] - x) * 272, (p[1] - y) * 200) < 16);
  c.onpointerdown = (e) => {
    const p = at(e);
    hold = near(p);
    if (hold < 0) {
      if (E.st.curve.length > 7 || E.st.curve.some((q) => Math.abs(q[0] - p[0]) < 0.04)) return;
      const pts = [...E.st.curve, p].sort((q, r) => q[0] - r[0]);
      hold = pts.indexOf(p); set({ curve: pts }); drawCurve();
    }
    c.setPointerCapture(e.pointerId);
  };
  c.onpointermove = (e) => {
    if (hold < 0) return;
    const [x, y] = at(e), pts = E.st.curve, end = hold === 0 || hold === pts.length - 1;
    set({ curve: pts.map((q, i) => (i !== hold ? q : [end ? q[0] : clamp(x, pts[i - 1][0] + 0.03, pts[i + 1][0] - 0.03), y])) }); drawCurve();
  };
  c.onpointerup = c.onpointercancel = () => { if (hold >= 0) { hold = -1; commit(); } };
  c.ondblclick = (e) => { const i = near(at(e)); if (i > 0 && i < E.st.curve.length - 1) { commit({ curve: E.st.curve.filter((_, n) => n !== i) }); drawCurve(); } };
  onChip('curve', (v) => { commit({ curve: { line: LINE, pop: [[0, 0], [0.25, 0.17], [0.75, 0.84], [1, 1]], down: [[0, 0], [0.5, 0.33], [1, 1]] }[v] }); drawCurve(); });
}

/* ---------- crop frame ---------- */
const ratio = (v) => { const { RW, RH } = geo(); return (v === 'orig' ? RW / RH : +v) * RH / RW; }; // in 0..1 units
function shaped(v) { const r = ratio(v), w = Math.min(1, r), h = w / r; return { x: (1 - w) / 2, y: (1 - h) / 2, w, h }; }
function frameBox() { const c = E.st.crop; $('#frame').hidden = E.compare; Object.assign($('#frame').style, { left: `${c.x * 100}%`, top: `${c.y * 100}%`, width: `${c.w * 100}%`, height: `${c.h * 100}%` }); }
function frameInput() {
  const f = $('#frame');
  f.innerHTML = [[0, 0, 'nwse'], [50, 0, 'ns'], [100, 0, 'nesw'], [100, 50, 'ew'], [100, 100, 'nwse'], [50, 100, 'ns'], [0, 100, 'nesw'], [0, 50, 'ew']].map(([x, y, c]) => `<i data-x="${x / 100}" data-y="${y / 100}" style="left:${x}%;top:${y}%;cursor:${c}-resize"></i>`).join('');
  let from = null;
  f.onpointerdown = (e) => {
    const h = e.target.closest('i');
    from = { x: e.clientX, y: e.clientY, c: E.st.crop, hx: h ? +h.dataset.x : null, hy: h ? +h.dataset.y : null };
    f.setPointerCapture(e.pointerId);
  };
  f.onpointermove = (e) => {
    if (!from) return;
    const box = $('#sheet').getBoundingClientRect(), dx = (e.clientX - from.x) / box.width, dy = (e.clientY - from.y) / box.height, c = from.c;
    if (from.hx === null) return set({ crop: { ...c, x: clamp(c.x + dx, 0, 1 - c.w), y: clamp(c.y + dy, 0, 1 - c.h) } });
    const min = 0.04;
    let l = c.x, t = c.y, r = c.x + c.w, b = c.y + c.h;
    if (from.hx === 0) l = clamp(l + dx, 0, r - min);
    if (from.hx === 1) r = clamp(r + dx, l + min, 1);
    if (from.hy === 0) t = clamp(t + dy, 0, b - min);
    if (from.hy === 1) b = clamp(b + dy, t + min, 1);
    let w = r - l, h = b - t;
    if (E.shape !== 'free') {
      const q = ratio(E.shape);
      if (from.hx === 0.5) w = h * q; else h = w / q;
      // The side opposite the handle stays put; shrink to whatever room is left there.
      const roomW = from.hx === 0 ? r : from.hx === 1 ? 1 - l : 1, roomH = from.hy === 0 ? b : from.hy === 1 ? 1 - t : 1;
      const k = Math.min(1, roomW / w, roomH / h);
      w *= k; h *= k;
      if (from.hx === 0) l = r - w; else if (from.hx === 0.5) l = clamp(c.x + c.w / 2 - w / 2, 0, 1 - w);
      if (from.hy === 0) t = b - h; else if (from.hy === 0.5) t = clamp(c.y + c.h / 2 - h / 2, 0, 1 - h);
    }
    set({ crop: { x: l, y: t, w, h } });
  };
  f.onpointerup = f.onpointercancel = () => { if (from) { from = null; commit(); } };
}

/* ---------- marked object ---------- */
// The mark is kept as a list of outlines and strokes, in 0..1 photo coordinates, and drawn into one canvas.
function maskCanvas() {
  if (!E.mask) { const c = document.createElement('canvas'); c.width = E.sw; c.height = E.sh; E.mask = c.getContext('2d', { willReadFrequently: true }); }
  return E.mask;
}
// Marks made by Rust arrive packed: a value, then how many pixels in a row have it.
function stampArea(c, runs) {
  const { sw, sh } = E, t = document.createElement('canvas'), x = t.getContext('2d'); t.width = sw; t.height = sh;
  const d = x.createImageData(sw, sh), px = new Uint32Array(d.data.buffer);
  for (let i = 0, at = 0; i < runs.length; i += 3) { const n = runs[i + 1] | runs[i + 2] << 8; if (runs[i]) px.fill((runs[i] << 24 | 0xffffff) >>> 0, at, at + n); at += n; }
  x.putImageData(d, 0, 0); c.drawImage(t, 0, 0); t.width = t.height = 1;
}
function stamp(c, s) {
  const { sw, sh } = E;
  if (s.kind === 'area') return stampArea(c, s.runs);
  c.fillStyle = c.strokeStyle = s.kind === 'rub' ? '#000' : '#fff';
  c.beginPath(); s.pts.forEach(([x, y]) => c.lineTo(x * sw, y * sh));
  if (s.kind === 'lasso') { c.closePath(); c.fill(); return; }
  c.lineWidth = s.width * Math.max(sw, sh); c.lineCap = c.lineJoin = 'round';
  if (s.pts.length === 1) c.lineTo(s.pts[0][0] * sw + 0.01, s.pts[0][1] * sh);
  c.stroke();
}
function paintMask(live) {
  if (!E.st.shape.length && !live && !E.mask) return;
  const c = maskCanvas();
  c.filter = 'none'; c.fillStyle = '#000'; c.fillRect(0, 0, E.sw, E.sh);
  c.filter = 'blur(0.7px)';
  for (const s of E.st.shape) stamp(c, s);
  if (live) stamp(c, live);
  gl.mask(c.canvas); E.rimmed = false;
}
// A blur of the mark, as wide as the marked thing is thick. The shading for "Bring it out" follows it.
function rim() {
  if (E.rimmed || !E.mask) return;
  const w = Math.ceil(E.sw / 2), h = Math.ceil(E.sh / 2), d = E.mask.getImageData(0, 0, E.sw, E.sh).data; let a = new Float32Array(w * h), b = new Float32Array(w * h), area = 0, edge = 0;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) a[y * w + x] = d[(Math.min(y * 2, E.sh - 1) * E.sw + Math.min(x * 2, E.sw - 1)) * 4];
  for (let i = 0; i < w * (h - 1); i++) if (a[i] > 127) { area++; if (!(a[i + 1] > 127 && a[i + w] > 127 && a[i - 1] > 127 && a[i - w] > 127)) edge++; }
  const r = clamp(Math.round(area / Math.max(edge, 1) / 3 - 0.5), 1, 40), k = 1 / (2 * r + 1);
  const run = (from, to, n, m, next, step) => { for (let q = 0; q < m; q++) { const o = q * next, last = o + (n - 1) * step; let s = from[o] * (r + 1); for (let p = 1; p <= r; p++) s += from[o + Math.min(p, n - 1) * step]; for (let p = 0, at = o; p < n; p++, at += step) { to[at] = s * k; s += from[p + r + 1 < n ? at + (r + 1) * step : last] - from[p > r ? at - r * step : o]; } } };
  for (let t = 0; t < 3; t++) { run(a, b, w, h, w, 1); run(b, a, h, w, 1, w); }
  E.rim = Uint8Array.from(a, (v) => v + 0.5); gl.rim(w, h, E.rim); E.rimmed = true;
}
// The strong contrast view, for finding things that blend into the sky.
const SEE = ['Shows faint edges, like a white plane in a white sky, so you can mark them.', 'This is only for looking. Paint over the hidden part with Smart brush, then go back to normal view.'];
async function seeing(on) {
  const me = E, b = $('#see'); me.see = on; me.seen = false;
  if (b) { b.setAttribute('aria-pressed', on); b.lastChild.textContent = on ? 'Back to normal view' : 'Show hidden parts'; b.nextElementSibling.textContent = SEE[+on]; }
  if (!on) { gl.see(); draw(); api.reveal(false).catch(() => {}); return; }
  try {
    const px = new Uint8Array(await api.reveal(true));
    if (E !== me) return;
    if (!me.see) return void api.reveal(false);
    gl.see(me.sw, me.sh, px); me.seen = true; draw();
  } catch (e) { if (E === me) { seeing(false); oops(e); } }
}
// With the markers hidden, a moving checkered line follows the edge of the mark instead of the pink.
const quiet = () => localStorage.getItem('ants') === '1';
function edges() {
  const { sw: w, sh: h } = E, d = E.mask.getImageData(0, 0, w, h).data, on = (x, y) => x >= 0 && y >= 0 && x < w && y < h && d[(y * w + x) * 4] > 127;
  const go = [[0, -1], [1, 0], [0, 1], [-1, 0]], left = [[-1, -1], [0, -1], [0, 0], [-1, 0]], seen = new Uint8Array(w * h), out = [];
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    if (!on(x, y) || on(x - 1, y) || seen[y * w + x]) continue;
    const line = []; let vx = x, vy = y + 1, k = 0, n = 0;
    do { // walk along the edge with the mark on the right
      if (k === 0) seen[(vy - 1) * w + vx] = 1;
      if (n++ % 3 === 0) line.push([vx / w, vy / h]);
      vx += go[k][0]; vy += go[k][1];
      const r = left[(k + 1) % 4], l = left[k];
      if (!on(vx + r[0], vy + r[1])) k = (k + 1) % 4; else if (on(vx + l[0], vy + l[1])) k = (k + 3) % 4;
    } while (vx !== x || vy !== y + 1 || k !== 0);
    if (n > 16) out.push(line);
  }
  return out;
}
function ants() {
  if (!E || E.tool !== 'object') return;
  if (!quiet() || !E.st.shape.length || !E.mask) return over('');
  const m = geo().m, path = edges().map((l) => `M${l.map(([x, y]) => { const p = m.transformPoint(new DOMPoint(x * E.W, y * E.H)); return `${p.x.toFixed(1)} ${p.y.toFixed(1)}`; }).join('L')}Z`).join('');
  over(`<path class="ant" d="${path}"/><path class="ant move" d="${path}"/>`);
}
async function findIt() {
  if (E.busy) return;
  const me = E, b = $('#find'); E.busy = true; b.disabled = true; b.lastChild.textContent = 'Looking…';
  try {
    const turn = E.turn + 1, r = new Uint8Array(await api.findObject(turn));
    if (E !== me) return;
    if (!r.length) return toast('I can’t see one clear thing here. Paint over it with Smart brush.');
    E.turn = r[0] > 1 ? turn : -1; commit({ shape: [{ kind: 'area', runs: r.slice(1) }] }); paintMask(); ants();
    toast(r[0] > 1 ? 'Marked. Not the right thing? Press Try another.' : 'Marked. Missed a bit? Paint over it with Smart brush.');
  } catch (err) { oops(err); } finally { me.busy = false; if (E === me && E.tool === 'object') panel(); }
}
const over = (svg) => { $('#over').innerHTML = svg; };

/* ---------- pointer on the photo ---------- */
function stageInput() {
  const cv = $('#cv'), ring = $('#brush');
  let drag = null;
  const spot = (e, box) => [(e.clientX - box.left) / E.css, (e.clientY - box.top) / E.css];
  const width = (g) => E.size[E.tool] / 100 * Math.max(g.w, g.h);
  const brushy = () => E.tool === 'retouch' || (E.tool === 'object' && E.mark !== 'lasso');
  const toPhoto = ([x, y], inv) => { const p = inv.transformPoint(new DOMPoint(x, y)); return [p.x / E.W, p.y / E.H]; };
  const trail = () => { const p = drag.seen.map((q) => q.join(',')).join(' '); over(E.tool === 'object' ? `<polygon points="${p}"/>` : `<polyline class="wash" style="stroke-width:${drag.w}" points="${p} ${drag.seen[0] && drag.seen.length === 1 ? `${drag.seen[0][0] + 0.1},${drag.seen[0][1]}` : ''}"/>`); };
  cv.onpointerdown = (e) => {
    if (E.picking && !e.button) { const b = cv.getBoundingClientRect(); return takeColor((e.clientX - b.left) / b.width, (e.clientY - b.top) / b.height); }
    if (e.button || E.busy || !['retouch', 'object'].includes(E.tool)) return;
    const g = geo(), box = cv.getBoundingClientRect(), inv = g.m.inverse(), p = spot(e, box);
    drag = { inv, box, w: width(g), seen: [p], pts: [toPhoto(p, inv)], rel: width(g) / g.s / Math.max(E.W, E.H) };
    cv.setPointerCapture(e.pointerId);
    if (E.tool === 'object' && E.mark !== 'lasso') { over(''); paintMask({ kind: E.mark, pts: drag.pts, width: drag.rel }); markLive(); } else trail();
  };
  const markLive = () => { gl.draw(E.st, E.place, { object: true, show: true, see: E.seen }); };
  cv.onpointermove = (e) => {
    if (brushy()) {
      const [x, y] = spot(e, drag ? drag.box : cv.getBoundingClientRect()), d = (drag ? drag.w : width({ w: E.gw, h: E.gh })) * E.css;
      ring.style.cssText = `display:block;width:${d}px;height:${d}px;left:${x * E.css}px;top:${y * E.css}px`;
    }
    if (!drag) return;
    for (const ev of e.getCoalescedEvents?.().length ? e.getCoalescedEvents() : [e]) { const p = spot(ev, drag.box), q = drag.seen[drag.seen.length - 1]; if (Math.hypot(p[0] - q[0], p[1] - q[1]) * E.css > 1.5) { drag.seen.push(p); drag.pts.push(toPhoto(p, drag.inv)); } }
    if (drag.wait) return;
    drag.wait = true; const me = drag;
    requestAnimationFrame(() => { me.wait = false; if (drag !== me) return; if (E.tool === 'object' && E.mark !== 'lasso') { stamp(maskCanvas(), { kind: E.mark, pts: me.pts, width: me.rel }); gl.mask(E.mask.canvas); markLive(); } else trail(); });
  };
  cv.onpointerup = cv.onpointercancel = async (e) => {
    if (!drag) return;
    const { pts, rel, seen } = drag, me = E; drag = null; over('');
    if (e.type === 'pointercancel') { paintMask(); ants(); return draw(); }
    try {
      if (E.tool === 'retouch') { E.busy = true; commit({ fixes: [...E.st.fixes, { kind: E.fix, pts, width: rel }] }); await syncFixes(); return; }
      const first = !E.st.shape.length; let s = { kind: E.mark, pts, width: rel };
      if (E.mark === 'lasso') {
        const xs = seen.map((p) => p[0] * E.css), ys = seen.map((p) => p[1] * E.css);
        if (seen.length < 6 || Math.max(...xs) - Math.min(...xs) < 8 || Math.max(...ys) - Math.min(...ys) < 8) return toast('Hold the button and draw all the way around it.');
        if (E.snap) s = { ...s, pts: await api.snap(pts) };
        if (E !== me) return;
      } else if (E.mark === 'smart') {
        E.busy = true; const runs = new Uint8Array(await api.smartBrush(pts, rel));
        if (E !== me) return;
        s = runs.length ? { kind: 'area', runs } : { ...s, kind: 'paint' };
      } else if (E.mark === 'rub' && first) { paintMask(); draw(); return toast('Mark something first.'); }
      commit({ shape: [...E.st.shape, s] }); paintMask(); panel(); ants();
    } catch (err) { oops(err); } finally { me.busy = false; }
  };
  cv.onpointerleave = () => { if (!drag) ring.style.display = 'none'; };
}

/* ---------- save ---------- */
const forRust = ({ shape, ...st }) => st;
async function sendMask() {
  if (!E.st.shape.length) return api.setMask(new Uint8Array(0));
  paintMask();
  rim();
  const n = E.sw * E.sh, d = E.mask.getImageData(0, 0, E.sw, E.sh).data, out = new Uint8Array(n + E.rim.length);
  for (let i = 0; i < n; i++) out[i] = d[i * 4];
  out.set(E.rim, n);
  return api.setMask(out);
}
// The finished picture on its own: cropped, with every edit, and one big button.
function finalView() {
  hush();
  if (E.busy || $('#dlg').open) return;
  const g = geo(E.st, false), k = Math.min(1, 2000 / Math.max(g.w, g.h)), w = Math.max(1, Math.round(g.w * k)), h = Math.max(1, Math.round(g.h * k)), d = $('#dlg');
  d.innerHTML = `<div class="final" style="--at:50%"><canvas class="large" width="${w}" height="${h}"></canvas><div class="old" hidden></div><input type="range" id="split" min="0" max="100" step="0.1" value="50" aria-label="Slide between the original and your edit" hidden><i class="cutLine" hidden></i><b class="l" hidden>Original</b><b class="r" hidden>Edited</b></div><p class="finalSize">${g.w.toLocaleString()} × ${g.h.toLocaleString()} pixels</p><div class="under"><button class="quiet" id="more">Keep editing</button><button class="quiet" id="before" aria-pressed="false">${icon('eye')}See original</button><button class="primary huge" id="finalSave">${icon('save')}Save</button></div>`;
  const me = E, shot = (st, c) => { if (st.out) rim(); gl.size(w, h); gl.draw(st, placeOf(g), { object: st.shape.length > 0 }); c.getContext('2d').drawImage(gl.canvas, 0, 0); E.css = 0; paint(); };
  shot(E.st, $('canvas', d));
  // The original, cropped the same way so the two line up. It is only made when asked for.
  const old = $('.old', d), split = $('#split'), before = $('#before');
  split.oninput = () => split.parentElement.style.setProperty('--at', `${split.value}%`);
  before.onclick = async () => {
    const on = !!old.hidden;
    if (on && !old.firstChild) {
      before.disabled = true;
      try {
        await syncFixes(START.fixes);
        if (E === me && old.isConnected) { const c = document.createElement('canvas'); c.width = w; c.height = h; shot(START, c); old.append(c); }
      } catch (e) { oops(e); } finally { if (E === me) await syncFixes(E.st.fixes).catch(oops); before.disabled = false; }
      if (!old.firstChild) return;
    }
    for (const x of [old, split, ...$$('.cutLine, b', split.parentElement)]) x.hidden = !on;
    before.setAttribute('aria-pressed', on); before.lastChild.textContent = on ? 'Hide original' : 'See original'; if (on) split.focus();
  };
  let go = false, down = null;
  d.classList.add('photo');
  d.onpointerdown = (e) => { down = e.target; }; // letting go of the slider outside the picture must not close it
  d.onclick = (e) => { if (e.target === d && down === d) d.close(); };
  $('#more').onclick = () => d.close(); $('#finalSave').onclick = () => { go = true; d.close(); };
  d.onclose = () => { d.classList.remove('photo'); for (const c of $$('canvas', d)) c.width = c.height = 1; d.onpointerdown = null; d.innerHTML = ''; d.onclose = null; if (go) save(); };
  d.showModal(); $('#finalSave').focus();
}
// Asks how to save and under what name. Resolves to { mode, name }, or null.
function askSave(canSwap) {
  const d = $('#dlg'), full = E.photo.name, dot = full.lastIndexOf('.'), stem = full.slice(0, dot), ext = full.slice(dot), copyExt = /^\.(png|gif|webp)$/i.test(ext) ? '.png' : '.jpg';
  const row = (id, ic, label, note) => `<button class="row" data-id="${id}">${icon(ic)}<span><b>${label}</b><small>${note}</small></span></button>`;
  d.innerHTML = `<h2>Save your photo</h2><label class="nameLabel" for="newName">Name</label><input id="newName" type="text" maxlength="150" spellcheck="false" autocomplete="off" value="${esc(stem)}">
    <div class="rows">${row('copy', 'plus', 'Save a copy', '')}${canSwap ? row('replace', 'save', 'Replace the original', '') : ''}${row('as', 'folder', 'Choose where to save', 'Pick the folder.')}${row('move', 'bin', 'Save elsewhere, delete original', '')}${row('many', 'many', 'Use these edits on more photos', 'Pick photos taken in the same light. Saves copies.')}</div><div class="btns"><button class="quiet" data-id="">Cancel</button></div>`;
  const box = $('#newName');
  const clean = () => { let v = box.value.replace(/[<>:"/\\|?*]/g, '').trim(); if (v.toLowerCase().endsWith(ext.toLowerCase())) v = v.slice(0, -ext.length); return v.replace(/[. ]+$/, ''); };
  const notes = () => {
    const n = clean(), changed = n !== stem;
    $('[data-id=copy] small', d).textContent = `Saved as ${changed ? n : `${stem} edited`}${copyExt}, next to the original.`;
    if (canSwap) $('[data-id=replace] small', d).textContent = `${changed ? `Renamed to ${n}${ext}. ` : ''}${E.bin === false ? `There is no ${BIN} on this drive, so the old version is kept in Pictures on ${PC}.` : `The old version goes to the ${BIN}.`}`;
    $('[data-id=move] small', d).textContent = E.bin === false ? `You pick the place. This drive has no ${BIN}, so the original is kept in Pictures on ${PC}.` : `You pick the place. The original goes to the ${BIN}.`;
    for (const id of ['copy', 'replace', 'as', 'move']) { const b = $(`[data-id=${id}]`, d); if (b) b.disabled = !n; }
  };
  box.oninput = notes; notes();
  return new Promise((done) => {
    let out = null;
    const finish = (mode) => { out = mode ? { mode, name: clean() } : null; d.close(); };
    box.onkeydown = (e) => { if (e.key === 'Enter' && clean()) { e.preventDefault(); finish('copy'); } };
    d.onclick = (e) => { const b = e.target.closest('button'); if (b) finish(b.dataset.id); };
    d.onclose = () => { d.innerHTML = ''; done(out); };
    d.showModal(); box.focus(); box.select();
  });
}
async function save() {
  if (E.busy || $('#dlg').open) return;
  if (E.st !== E.hist[E.hi]) commit();
  const canSwap = /\.(jpe?g|jfif|png)$/i.test(E.photo.name);
  const pick = await askSave(canSwap);
  if (!pick || !E) return;
  const { mode, name } = pick;
  if (mode === 'many') {
    const { adj, look, amount, curve, mix } = E.st; // marks belong to one photo, so single-color changes go everywhere
    try { const list = await api.pickPhotos(true); if (list.length) await fixAll(list, forRust({ ...START, adj, look, amount, curve, mix })); } catch (err) { oops(err); }
    return;
  }
  const me = E, btn = $('#save'), state = E.st;
  E.busy = true; btn.disabled = true; btn.textContent = 'Saving…';
  try {
    await sendMask();
    const r = await api.save(forRust(state), mode, name);
    if (r && E === me) {
      me.saved = state;
      const moved = mode === 'move', swap = moved || mode === 'replace';
      if (swap) me.replaced = r.photo;
      toast(moved ? `Saved as ${r.photo.name}. The original is in ${r.kept ? `Pictures on ${PC}` : `the ${BIN}`}.` : mode === 'replace' ? `Original replaced${r.photo.name !== me.photo.name ? `, now called ${r.photo.name}` : ''}${r.kept ? '. The old one is in Pictures.' : ''}` : `Saved as ${r.photo.name}`, 'Show it', () => api.show(r.photo.path));
      // The file on disk now has these edits, so carry on from it instead of adding them twice.
      if (swap) { const { back, replaced } = me; api.setDirty(false); gl.close(); gl = null; await openEditor(r.photo, (later) => back(later || replaced)); }
    }
  } catch (err) { oops(err); }
  me.busy = false;
  if (E === me) { btn.disabled = false; btn.innerHTML = `${icon('save')}Save`; tools(); }
}

// Fixes many photos and saves copies. With no edits given, each photo gets what it needs.
export async function fixAll(photos, edits) {
  const list = photos.filter((p) => p.editable).map((p) => p.path), d = $('#dlg'), n = list.length, what = n === 1 ? '1 photo' : `${n.toLocaleString()} photos`;
  if (!n) return toast('None of these photos can be edited.');
  const note = 'New copies go in a folder called “Edited”. Your originals are not touched.';
  const go = edits ? await ask(`Use these edits on ${what}?`, `The light, color and look are copied. Crop, fixes and marked objects are not. ${note}`, [{ id: 'go', label: 'Start', main: true }, { id: 'no', label: 'Not now' }])
    : await ask(`Fix ${what}?`, note, [{ id: 'go', icon: 'light', label: 'Fix the light', note: 'Natural. Each photo gets the brightness and color it needs.' }, { id: 'style', icon: 'wand', label: 'Style them', note: 'Bolder. Picks the best looking style for each photo.' }]);
  if (!go || go === 'no') return;
  d.innerHTML = '<h2>Fixing your photos</h2><p id="step">Starting…</p><div class="track big"><i></i></div><div class="btns"><button class="quiet" id="halt">Stop</button></div>';
  d.onclick = null; d.onclose = () => api.stop(); d.showModal();
  $('#halt').onclick = () => { $('#step', d).textContent = 'Finishing the last ones…'; api.stop(); };
  api.onProgress((i, all) => { if (!$('#step', d)) return; $('#step', d).textContent = `${i.toLocaleString()} of ${all.toLocaleString()}`; $('.track i', d).style.transform = `scaleX(${i / all})`; });
  try {
    const r = await api.fixAll(list, edits || null, go === 'style');
    if (r.first) toast(`${r.done.toLocaleString()} saved in “Edited”${r.bad.length ? `, ${r.bad.length} could not be fixed` : ''}`, 'Show them', () => api.show(r.first)); else toast('No photos were saved.');
  } catch (e) { oops(e); } finally { d.onclose = null; d.close(); d.innerHTML = ''; }
}

export function editorKey(e) {
  if (!E || E.busy) return;
  const k = e.key.toLowerCase();
  if (!(MAC ? e.metaKey : e.ctrlKey)) return;
  if (k === 's') { e.preventDefault(); save(); }
  else if (k === 'y' || (k === 'z' && e.shiftKey)) { e.preventDefault(); travel(1); }
  else if (k === 'z') { e.preventDefault(); travel(-1); }
}
