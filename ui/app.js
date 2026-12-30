import { BIN, PC, MAC, $, $$, esc, plural, src, size, icon, toast, hush, ask, oops, bar, api, on } from './ui.js';
import { openEditor, guideTry, editorKey, leaveEditor, shutEditor, fixAll } from './editor.js';

const view = $('#view');
const KEEP = 'keep', CUT = 'cut';
let S = null; // current sort: { dir, name, deep, photos, i, choice: Map(path -> keep|cut) }
let P = null; // a second pass over one stack: { photos, i, was, back }
let screen = 'home';
let onKey = null;

function show(name, html, header = {}) {
  screen = name;
  onKey = null;
  document.body.dataset.screen = name;
  hush();
  document.body.style.removeProperty('--pull');
  view.innerHTML = html;
  view.scrollTop = 0;
  bar(header);
}

/* ---------- saved progress ---------- */
const store = {
  get: () => { try { return JSON.parse(localStorage.getItem('sort')); } catch { return null; } },
  put() {
    if (!S) return;
    localStorage.setItem('sort', JSON.stringify({ dir: S.dir, name: S.name, deep: S.deep, total: S.photos.length, choices: S.photos.slice(0, S.i).map((p) => [p.path, S.choice.get(p.path)]) }));
  },
  clear: () => localStorage.removeItem('sort'),
};

/* ---------- home ---------- */
export function home() {
  S = P = null;
  const saved = store.get();
  const left = saved && saved.choices.length;
  show('home', `
    <div class="home">
      <h1 class="brand"><img class="mark" src="logo.svg" alt="">Selenium</h1>
      <div class="doors">
        <button class="door sort" id="goSort">
          <span class="fan" aria-hidden="true"><i class="print p1"></i><i class="print p2"></i><i class="print p3"></i></span>
          <span class="doorText"><b>Sort a folder</b><span>Go through your photos one at a time. Left removes, right saves.</span></span>
          <span class="primary fake">${icon('folder')}Choose a folder</span>
        </button>
        <button class="door edit" id="goEdit">
          <span class="split" aria-hidden="true"><i class="print"></i><i class="print toned"></i><em></em></span>
          <span class="doorText"><b>Edit a photo</b><span>Let Selenium style it, or fix the light and color yourself.</span></span>
          <span class="quiet fake">${icon('looks')}Choose a photo</span>
        </button>
      </div>
      ${left ? `<div class="resume"><span>You sorted <b>${left.toLocaleString()} of ${plural(saved.total)}</b> in ${esc(saved.name)}.</span><button class="quiet" id="resume">Keep going</button><button class="ghost" id="forget">Start fresh</button></div>`
      : ''}
      <p class="hint">Photos too bright or too dark? <button class="link" id="goAll">Fix a whole folder at once</button>. You can also drop a folder or a photo anywhere in this window.</p>
    </div>`);
  $('#goSort').onclick = () => api.pickFolder().then((r) => r && begin(r)).catch(oops);
  $('#goAll').onclick = () => api.pickFolder().then((r) => { if (!r) return; if (!r.here.length) return toast(`There are no photos in ${r.name}.`); return fixAll(r.here); }).catch(oops);
  $('#goEdit').onclick = () => api.pickPhotos(false).then(([p]) => p && edit(p, home)).catch(oops);
  if (left) {
    $('#resume').onclick = () => api.scan(saved.dir).then((r) => start(r, saved.deep, saved)).catch(() => toast(`${saved.name} can't be opened. Is the drive connected?`));
    $('#forget').onclick = () => { store.clear(); home(); };
  }
}

// A replaced photo may come back with a new name. Keep it in the same stack.
function renew(p, now) {
  if (!now) return;
  const c = S?.choice.get(p.path);
  if (c && now.path !== p.path) { S.choice.delete(p.path); S.choice.set(now.path, c); }
  Object.assign(p, now);
  if (c && store.get()) store.put();
}
function edit(photo, back) {
  if (!photo.editable) return toast("This kind of photo can be sorted, but not edited yet.");
  screen = 'editor';
  onKey = null;
  document.body.dataset.screen = 'editor';
  openEditor(photo, back);
}

async function begin(r) {
  const saved = store.get();
  if (saved && saved.dir === r.dir && saved.choices.length) {
    const a = await ask(`Pick up where you left off?`, `You already sorted ${plural(saved.choices.length)} in ${r.name}.`, [{ id: 'go', label: 'Keep going', main: true }, { id: 'new', label: 'Start over' }]);
    if (!a) return;
    if (a === 'go') return start(r, saved.deep, saved);
  }
  if (!r.here.length && !r.nested.length) return toast(`There are no photos in ${r.name}.`);
  let deep = !r.here.length;
  if (r.here.length && r.nested.length) {
    const a = await ask('Include the folders inside?', `${r.name} has ${plural(r.here.length)}, plus ${r.nested.length.toLocaleString()} more in folders inside it.`, [{ id: 'no', label: 'Just this folder', main: true }, { id: 'yes', label: `Include all ${(r.here.length + r.nested.length).toLocaleString()}` }]);
    if (!a) return;
    deep = a === 'yes';
  }
  start(r, deep);
}

function start(r, deep, saved) {
  const all = deep ? [...r.here, ...r.nested] : r.here;
  const byPath = new Map(all.map((p) => [p.path, p]));
  const choice = new Map((saved ? saved.choices : []).filter(([p]) => byPath.has(p)));
  const photos = [...[...choice.keys()].map((p) => byPath.get(p)), ...all.filter((p) => !choice.has(p.path))];
  if (!photos.length) { store.clear(); home(); return toast(`There are no photos left in ${r.name}.`); }
  S = { dir: r.dir, name: r.name, deep, photos, choice, i: choice.size };
  api.hasBin(S.dir).catch(() => {}); // ask early so the end screen is instant
  sort();
}

/* ---------- sorting ---------- */
const stackOf = (c) => S.photos.filter((p) => S.choice.get(p.path) === c);
const preload = [];

const deck = () => P || S;
// Go through one stack again, exactly like the first sort.
function again(stack, back) {
  const photos = stackOf(stack);
  if (!photos.length) return toast('That stack is empty.');
  P = { photos, i: 0, was: [], back, name: stack === KEEP ? 'Main stack' : 'Separation stack' };
  sort();
}
function endPass() { const { back } = P; P = null; back(); }

function sort() {
  if (deck().i >= deck().photos.length) return P ? endPass() : finished();
  show('sort', `
    <div class="glow cutGlow"></div><div class="glow keepGlow"></div>
    <div class="track"><i></i></div>
    <div class="table" id="table"></div>
    <div class="controls">
      <div class="pile" id="cutPile"><span class="heap"></span><span><b></b>Separation stack</span></div>
      <div class="acts">
        <button class="act cut" id="cut">${icon('left')}Remove</button>
        <button class="round" id="undo" title="Undo (Backspace)" aria-label="Undo">${icon('undo')}</button>
        <button class="act keep" id="keep">Save${icon('right')}</button>
      </div>
      <div class="pile right" id="keepPile"><span><b></b>Main stack</span><span class="heap"></span></div>
    </div>
    <p class="keys">Drag left or right to sort. Drag up to go back one. Click the photo for its details.</p>`,
    P ? { back: 'Finish early', onBack: endPass, where: '', tools: '' } : { back: 'Home', onBack: home, where: '', tools: `<button class="ghost" id="editThis">${icon('looks')}Edit this photo</button>` });
  $('#cut').onclick = () => decide(CUT);
  $('#keep').onclick = () => decide(KEEP);
  $('#undo').onclick = undo;
  if (!P) $('#editThis').onclick = () => edit(S.photos[S.i], async (replaced) => {
    renew(S.photos[S.i], replaced);
    sort();
  });
  onKey = (e) => {
    if (e.key === 'ArrowLeft') decide(CUT);
    else if (e.key === 'ArrowRight') decide(KEEP);
    else if (e.key === 'Backspace' || e.key === 'ArrowUp' || e.key === 'ArrowDown' || ((MAC ? e.metaKey : e.ctrlKey) && e.key === 'z')) undo();
    else if (e.key === ' ' && !e.target.closest('button')) $('.card.now')?.classList.toggle('flip');
    else return;
    e.preventDefault();
  };
  deal();
}

function card(p, cls) {
  const el = document.createElement('div');
  el.className = `card ${cls}`;
  const when = new Date(p.mtime).toLocaleDateString(undefined, { day: 'numeric', month: 'long', year: 'numeric' });
  el.innerHTML = `<div class="turn"><div class="face"><img draggable="false" alt="${esc(p.name)}"><span class="stamp no">Remove</span><span class="stamp yes">Save</span><span class="stamp prev">Back one</span></div>
    <div class="face rear"><b>${esc(p.name)}</b><dl><dt>Last changed</dt><dd>${when}</dd><dt>File size</dt><dd>${size(p.size)}</dd><dt>Dimensions</dt><dd class="dim">Not known</dd><dt>Folder</dt><dd>${esc(p.dir)}</dd></dl></div></div>`;
  const img = $('img', el);
  img.onerror = () => { const n = document.createElement('div'); n.className = 'noPreview'; n.innerHTML = `<b>${esc(p.name)}</b><span>This photo can't be shown here. You can still sort it.</span>`; img.replaceWith(n); };
  img.decoding = 'async'; img.src = src(p);
  if (cls === 'now') api.dims(p.path).then(([w, h]) => { $('.dim', el).textContent = `${w} × ${h}`; }).catch(() => {});
  return el;
}

function deal(from) {
  const table = $('#table');
  $$('.now, .next', table).forEach((c) => c.remove());
  const { photos, i } = deck(), now = photos[i], next = photos[i + 1];
  if (next) table.prepend(card(next, 'next'));
  const el = card(now, 'now');
  if (from) { el.style.transform = fling(from); el.style.opacity = 0; requestAnimationFrame(() => requestAnimationFrame(() => { el.style.transform = ''; el.style.opacity = ''; })); }
  table.append(el);
  grab(el);
  preload.length = 0;
  for (const p of photos.slice(i + 2, i + 4)) { const im = new Image(); im.src = src(p); preload.push(im); }
  tally();
}

function tally() {
  const { photos, i, name } = deck();
  $('#where').innerHTML = `<b>${esc(name)}</b> ${(i + 1).toLocaleString()} of ${photos.length.toLocaleString()}`;
  $('.track i').style.transform = `scaleX(${i / photos.length})`;
  $('#undo').disabled = i === 0;
  if (!P) $('#editThis').hidden = !photos[i].editable;
  for (const [id, c] of [['#cutPile', CUT], ['#keepPile', KEEP]]) {
    const list = stackOf(c);
    $(`${id} b`).textContent = list.length.toLocaleString();
    $(`${id} .heap`).innerHTML = list.slice(-3).map((p) => `<img alt="" src="${esc(src(p, 320))}">`).join('');
  }
}

const fling = (c) => (c === KEEP ? 'translateX(105vw) rotate(16deg)' : 'translateX(-105vw) rotate(-16deg)');
const pull = (v) => document.body.style.setProperty('--pull', v);
let settle;

function decide(c) {
  const el = $('.card.now');
  if (!el || screen !== 'sort') return;
  const d = deck(), path = d.photos[d.i].path;
  if (P) P.was[P.i] = S.choice.get(path);
  S.choice.set(path, c);
  d.i++;
  store.put();
  el.className = `card gone ${c}`;
  el.style.transform = fling(c);
  setTimeout(() => el.remove(), 420);
  document.body.classList.remove('dragging');
  pull(c === KEEP ? 1 : -1);
  clearTimeout(settle);
  if (d.i >= d.photos.length) { settle = setTimeout(() => { if (screen === 'sort') sort(); }, 420); return; }
  settle = setTimeout(() => pull(0), 200);
  deal();
}

function undo() {
  const d = deck();
  if (screen !== 'sort') return;
  if (!d.i) return toast('This is the first photo.');
  clearTimeout(settle);
  d.i--;
  const p = d.photos[d.i].path, was = S.choice.get(p);
  if (P) S.choice.set(p, P.was[P.i]); else S.choice.delete(p);
  store.put();
  pull(0);
  deal(was);
}

function grab(el) {
  let x0 = null, y0, dx = 0, dy = 0, t0;
  const up = () => dy < 0 && -dy > Math.abs(dx) * 1.2;
  el.onpointerdown = (e) => { if (e.button) return; x0 = e.clientX; y0 = e.clientY; dx = dy = 0; t0 = performance.now(); el.setPointerCapture(e.pointerId); document.body.classList.add('dragging'); };
  el.onpointermove = (e) => {
    if (x0 === null) return;
    dx = e.clientX - x0; dy = e.clientY - y0;
    const rise = up();
    el.style.transform = rise ? `translate(${dx * 0.3}px, ${dy}px)` : `translate(${dx}px, ${dy * 0.35}px) rotate(${dx / 45}deg)`;
    el.classList.toggle('rise', rise && dy < -40);
    pull(rise ? 0 : Math.max(-1, Math.min(1, dx / 220)));
  };
  const drop = (e) => {
    if (x0 === null) return;
    x0 = null;
    document.body.classList.remove('dragging');
    el.classList.remove('rise');
    if (e.type === 'pointerup' && up() && (dy < -90 || (dy < -40 && -dy / Math.max(1, performance.now() - t0) > 0.6))) { el.style.transform = ''; pull(0); return undo(); }
    const speed = dx / Math.max(1, performance.now() - t0);
    const go = Math.abs(dx) > 130 || (Math.abs(speed) > 0.7 && Math.abs(dx) > 40);
    if (e.type === 'pointerup' && go) return decide(dx > 0 ? KEEP : CUT);
    el.style.transform = '';
    pull(0);
    if (e.type === 'pointerup' && Math.hypot(dx, dy) < 6) el.classList.toggle('flip');
  };
  el.onpointerup = drop;
  el.onpointercancel = drop;
}

/* ---------- all sorted: what happens to the separation stack ---------- */
const backToSort = () => { S.i = S.photos.length; undoLast(); };
function undoLast() { S.i--; S.choice.delete(S.photos[S.i].path); store.put(); sort(); }

async function finished() {
  const cut = stackOf(CUT).length, keep = stackOf(KEEP).length;
  if (!cut) { store.clear(); return done({ title: 'Nothing to remove', text: `All ${plural(keep)} are in your main stack.` }); }
  const bin = await api.hasBin(S.dir).catch(() => true);
  const pile = (c, n, label) => `<button class="row stackRow" data-again="${c}" ${n ? '' : 'disabled'}><span class="heap">${stackOf(c).slice(-3).map((p) => `<img alt="" src="${esc(src(p, 320))}">`).join('')}</span><span><b>${label}</b><small>${plural(n)}. Swipe through them again.</small></span></button>`;
  show('finished', `
    <div class="center">
      <h1>All sorted</h1>
      <p class="lead">You saved ${plural(keep)} to the main stack and put ${plural(cut)} in the separation stack.</p>
      <h2>Want another look first?</h2>
      <div class="rows pair">${pile(CUT, cut, 'Separation stack')}${pile(KEEP, keep, 'Main stack')}</div>
      <h2>What should happen to the separation stack?</h2>
      ${bin ? '' : `<p class="notice">These photos are on a USB stick, memory card or another drive. Selenium can’t use the ${BIN} there, so deleting can’t be undone.</p>`}
      <div class="rows">
        ${bin ? `<button class="row" data-act="trash">${icon('bin')}<span><b>Delete them</b><small>They go to the ${BIN}, so you can still get them back.</small></span></button>`
        : `<button class="row" data-act="pc">${icon('save')}<span><b>Take them off the drive, keep them on ${PC}</b><small>Safest. They go to Pictures, in “Removed by Selenium”.</small></span></button>
        <button class="row" data-act="erase">${icon('bin')}<span><b>Delete them for good</b><small>Frees the space right away. You can’t get them back.</small></span></button>`}
        <button class="row" data-act="own">${icon('stack')}<span><b>Put them in their own folder</b><small>Makes a folder called “Separation stack” inside ${esc(S.name)}.</small></span></button>
        <button class="row" data-act="move">${icon('folder')}<span><b>Move them somewhere else</b><small>You pick the folder.</small></span></button>
      </div>
      <p class="hint">You'll see the photos before anything happens.</p>
    </div>`, { back: 'Back to sorting', onBack: backToSort });
  $$('[data-again]').forEach((b) => { b.onclick = () => again(b.dataset.again, finished); });
  $$('[data-act]').forEach((b) => { b.onclick = async () => {
    const act = b.dataset.act;
    try {
      const dest = act === 'move' ? await api.pickDestination() : act === 'pc' ? await api.keepOnPC(S.name) : S.dir;
      if (dest) review(act, dest);
    } catch (e) { oops(e); }
  }; });
}

function review(act, dest) {
  let tab = CUT;
  const del = act === 'trash' || act === 'erase';
  const folder = dest.split(/[\\/]/).filter(Boolean).pop();
  show('review', `
    <div class="reviewHead"><h1></h1><p class="lead"></p>
      <div class="tabs"><button data-tab="cut"></button><button data-tab="keep"></button></div><button class="quiet swipe" id="swipe">${icon('stack')}Swipe through this stack</button></div>
    <div class="grid" id="grid"></div>
    <div class="dock"><span id="dockText"></span><button class="primary" id="go"></button></div>`,
    { back: 'Back', onBack: finished, where: `<b>${esc(S.name)}</b>` });

  const labels = () => {
    const c = stackOf(CUT).length, k = stackOf(KEEP).length;
    $('h1', view).textContent = tab === CUT ? 'Here are the removed photos' : 'Here is your main stack';
    $('.lead', view).textContent = tab === CUT ? 'Changed your mind about one? Add it back to the main stack.' : 'These stay where they are. You can still take one out.';
    $('[data-tab=cut]').innerHTML = `Separation stack <b>${c.toLocaleString()}</b>`;
    $('[data-tab=keep]').innerHTML = `Main stack <b>${k.toLocaleString()}</b>`;
    $$('[data-tab]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.tab === tab));
    $('#dockText').textContent = !c ? 'The separation stack is empty, so nothing will be removed.' : act === 'erase' ? 'This can’t be undone.' : del ? `${plural(k)} in the main stack will stay.` : `They will go to ${act === 'own' ? 'Separation stack' : act === 'pc' ? `Pictures on ${PC}` : folder}. ${plural(k)} will stay.`;
    const go = $('#go');
    go.textContent = !c ? 'Finish' : act === 'erase' ? `Delete ${plural(c)} for good` : del ? `Delete ${plural(c)}` : `Move ${plural(c)}`;
    go.classList.toggle('danger', !!c && del);
  };
  const empty = () => { if (!$('.tile')) $('#grid').innerHTML = `<p class="empty">${tab === CUT ? 'Nothing here. Every photo is in the main stack.' : 'Nothing here. Every photo is in the separation stack.'}</p>`; };
  const fill = () => { $('#grid').innerHTML = stackOf(tab).map((p) => tile(p, tab === CUT ? 'Add to main stack' : 'Move to separation stack', tab === CUT ? 'plus' : 'minus')).join(''); labels(); empty(); };
  $$('[data-tab]').forEach((b) => { b.onclick = () => { tab = b.dataset.tab; fill(); }; });
  const swap = (p) => {
    const to = tab === CUT ? KEEP : CUT;
    S.choice.set(p.path, to);
    store.put();
    $$('.tile').find((t) => t.dataset.p === p.path)?.remove(); labels(); empty();
    toast(to === KEEP ? 'Added to the main stack' : 'Moved to the separation stack');
  };
  $('#grid').onclick = (e) => {
    const t = e.target.closest('.tile');
    if (!t) return;
    const p = S.photos.find((x) => x.path === t.dataset.p);
    if (e.target.closest('.swap')) return swap(p);
    enlarge(stackOf(tab), p, tab === CUT ? 'Add to main stack' : 'Move to separation stack', tab === CUT ? 'plus' : 'minus', swap);
  };
  $('#swipe').onclick = () => again(tab, () => review(act, dest));
  $('#go').onclick = async () => {
    const n = stackOf(CUT).length;
    if (act === 'erase' && n && (await ask(`Delete ${plural(n)} for good?`, `This drive has no ${BIN}, so there is no way to get them back.`, [{ id: 'no', label: 'Keep them', main: true }, { id: 'yes', label: 'Delete for good' }])) !== 'yes') return;
    carryOut(act, dest);
  };
  fill();
}

const tile = (p, label, ic) => `<figure class="tile" data-p="${esc(p.path)}"><button class="pic" title="${esc(p.name)}"><img loading="lazy" decoding="async" alt="${esc(p.name)}" src="${esc(src(p, 320))}"></button><button class="swap">${icon(ic)}${label}</button></figure>`;

// One photo, big, with its action underneath. The arrows go through the rest of the stack.
function enlarge(list, p, label, ic, act) {
  const d = $('#dlg');
  let i = list.indexOf(p);
  const draw = () => {
    p = list[i];
    d.innerHTML = `<img class="large" alt="${esc(p.name)}" src="${esc(src(p, 1900))}"><div class="under"><button class="round" id="prev" aria-label="Previous photo" ${i ? '' : 'disabled'}>${icon('left')}</button><button class="primary" id="act">${icon(ic)}${label}</button><button class="round" id="next" aria-label="Next photo" ${i < list.length - 1 ? '' : 'disabled'}>${icon('right')}</button><button class="quiet" id="shut">Close</button></div>`;
    $('#prev').onclick = () => go(-1); $('#next').onclick = () => go(1); $('#shut').onclick = () => d.close();
    $('#act').onclick = () => { d.close(); act(p); };
    $('#act').focus();
  };
  const go = (n) => { if (list[i + n]) { i += n; draw(); } };
  d.classList.add('photo');
  d.onclick = (e) => { if (e.target === d) d.close(); };
  d.onkeydown = (e) => { if (e.key === 'ArrowLeft') go(-1); else if (e.key === 'ArrowRight') go(1); };
  d.onclose = () => { d.classList.remove('photo'); d.onkeydown = null; d.innerHTML = ''; };
  draw(); d.showModal();
}

async function carryOut(act, dest) {
  const list = stackOf(CUT), keep = stackOf(KEEP);
  if (!list.length) { store.clear(); return done({ title: 'Nothing was removed', text: `All ${plural(keep.length)} are in your main stack.` }); }
  const go = $('#go');
  $$('#view button, #back, #barTools button').forEach((b) => { b.disabled = true; }); // not the window buttons, which nothing would switch back on
  go.classList.add('busy');
  api.onProgress((n, total) => { if (go.isConnected) go.textContent = `${n.toLocaleString()} of ${total.toLocaleString()}`; });
  try {
    const paths = list.map((p) => p.path);
    let results, dir;
    const del = act === 'trash' || act === 'erase';
    if (del) results = await api[act](paths);
    else ({ results, dir } = await api.move(paths, dest, act === 'own'));
    const ok = results.filter((r) => r.ok), bad = results.filter((r) => !r.ok);
    // Anything that could not be removed stays sorted, so no swiping is lost.
    if (bad.length) store.put(); else store.clear();
    const name = dir && dir.split(/[\\/]/).filter(Boolean).pop();
    done({
      title: ok.length ? (del ? `${plural(ok.length)} deleted` : `${plural(ok.length)} moved`) : 'No photos were removed',
      text: `${ok.length ? (act === 'erase' ? 'They are gone from the drive. ' : del ? `You can restore ${ok.length === 1 ? 'it' : 'them'} from the ${BIN}. ` : `${ok.length === 1 ? 'It is' : 'They are'} in ${name}. `) : ''}${keep.length ? `Your main stack has ${plural(keep.length)}, right where ${keep.length === 1 ? 'it was' : 'they were'}.` : ''}`,
      bad, moved: del ? null : ok.filter((r) => r.to !== r.path), dir,
    });
  } catch (e) { oops(e); review(act, dest); }
}

function done({ title, text, bad = [], moved, dir }) {
  const keep = stackOf(KEEP), root = S.dir;
  const page = () => show('done', `
    <div class="reviewHead"><h1>${esc(title)}</h1><p class="lead">${esc(text)}</p>
      ${bad.length ? `<details class="bad" open><summary>${plural(bad.length)} could not be removed</summary><ul>${bad.map((b) => `<li><b>${esc(b.path.split(/[\\/]/).pop())}</b> ${esc(b.error)}</li>`).join('')}</ul></details>` : ''}
      <div class="btns">${bad.length ? '<button class="primary" id="retry">Try another way</button>' : ''}<button class="${bad.length ? 'quiet' : 'primary'}" id="fin">Done</button><button class="quiet" id="open">${icon('folder')}Open ${esc(S.name)}</button>
      ${dir ? `<button class="quiet" id="openCut">Open the removed photos</button>` : ''}${moved && moved.length ? '<button class="quiet" id="put">Put them back</button>' : ''}</div>
      ${keep.length ? '<h2>Your main stack</h2><p class="hint">Click a photo to see it big, or edit one.</p><div class="btns"><button class="quiet" id="light">' + icon('wand') + 'Fix the lighting on all of them</button></div>' : ''}</div>
    <div class="grid">${keep.map((p) => tile(p, 'Edit', 'looks')).join('')}</div>`, { where: `<b>${esc(S.name)}</b>` });
  const wire = () => {
    page();
    $('#fin').onclick = home;
    if ($('#retry')) $('#retry').onclick = async () => { // carry on with whatever is still there
      const saved = store.get();
      try { if (saved) start(await api.scan(saved.dir), saved.deep, saved); else home(); } catch (e) { oops(e); }
    };
    if ($('#light')) $('#light').onclick = () => fixAll(keep);
    $('#open').onclick = () => api.show(root).catch(oops);
    if ($('#openCut')) $('#openCut').onclick = () => api.show(dir).catch(oops);
    if ($('#put')) $('#put').onclick = async () => {
      $('#put').disabled = true;
      try {
        const r = await api.putBack(moved.map((m) => [m.to, m.path]));
        const n = r.filter((x) => x.ok).length;
        const failed = r.filter((x) => !x.ok);
        done({ title: `${plural(n)} put back`, text: 'Everything is back where it came from.', bad: failed });
      } catch (e) { oops(e); }
    };
    $('.grid', view).onclick = (e) => {
      const t = e.target.closest('.tile');
      if (!t) return;
      const p = keep.find((x) => x.path === t.dataset.p);
      const go = (q) => edit(q, (replaced) => { renew(q, replaced); wire(); });
      if (e.target.closest('.swap')) go(p); else enlarge(keep, p, 'Edit this photo', 'looks', go);
    };
  };
  wire();
}

/* ---------- window-wide input ---------- */
view.addEventListener('error', (e) => { // a thumbnail that can't be shown becomes its file name
  if (e.target.matches?.('.pic img')) { const s = document.createElement('span'); s.className = 'noThumb'; s.textContent = e.target.alt; e.target.replaceWith(s); }
  else if (e.target.matches?.('.heap img')) e.target.removeAttribute('src');
}, true);
addEventListener('keydown', (e) => {
  if ($('#dlg').open) return;
  if (screen === 'editor') return editorKey(e);
  if (onKey) onKey(e);
});
on('tauri://drag-drop', async ({ payload }) => {
  const f = payload.paths?.[0];
  if (!f || $('#dlg').open) return;
  if (screen === 'editor' && !(await leaveEditor())) return;
  try {
    const r = await api.dropped(f);
    if (!r.folder && !r.photo) return toast('Drop a photo or a folder of photos.');
    if (screen === 'editor') shutEditor();
    if (r.folder) { home(); begin(r.folder); } else { if (S && screen === 'sort') store.put(); edit(r.photo, home); }
  } catch (err) { oops(err); }
});
on('ask-close', async () => { if (!$('#dlg').open && await leaveEditor()) api.win('quit'); });
$('#guides').innerHTML = `${icon('book')}Guides`;
$('#guides').onclick = () => api.guides().catch(oops);
on('guide-try', ({ payload }) => { if (!$('#dlg').open) guideTry(payload); });
$$('[data-win]').forEach((b) => { b.onclick = () => api.win(b.dataset.win); });
addEventListener('contextmenu', (e) => e.preventDefault());
home();
