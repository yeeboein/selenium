export const $ = (s, r = document) => r.querySelector(s);
export const $$ = (s, r = document) => [...r.querySelectorAll(s)];
export const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
export const plural = (n, w = 'photo') => `${n.toLocaleString()} ${w}${n === 1 ? '' : 's'}`;
// What this computer calls things.
export const MAC = /Macintosh/.test(navigator.userAgent), WIN = /Windows/.test(navigator.userAgent);
export const BIN = WIN ? 'Recycle Bin' : 'Trash', PC = WIN ? 'this PC' : 'this computer';
if (MAC) document.documentElement.classList.add('mac');
export const src = (p, long = 1400) => `${WIN ? 'http://sel.localhost' : 'sel://localhost'}/?p=${encodeURIComponent(p.path)}&s=${long}&v=${p.mtime}`;
export const size = (b) => (b > 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`);

const P = {
  back: '<path d="M15 5l-7 7 7 7"/>',
  left: '<path d="M20 12H5M11 6l-6 6 6 6"/>',
  right: '<path d="M4 12h15M13 6l6 6-6 6"/>',
  undo: '<path d="M8 5L4 9l4 4"/><path d="M4 9h10a5.5 5.5 0 010 11h-3"/>',
  redo: '<path d="M16 5l4 4-4 4"/><path d="M20 9H10a5.5 5.5 0 000 11h3"/>',
  folder: '<path d="M3 7a2 2 0 012-2h4l2 2.5h8a2 2 0 012 2V17a2 2 0 01-2 2H5a2 2 0 01-2-2z"/>',
  bin: '<path d="M4 7h16M9 7V4.5h6V7M6.5 7l1 13h9l1-13M10 11v5.5M14 11v5.5"/>',
  stack: '<rect x="4" y="9" width="16" height="11" rx="1.5"/><path d="M6.5 6h11M9 3h6"/>',
  looks: '<circle cx="9" cy="9.5" r="5.5"/><circle cx="15" cy="9.5" r="5.5"/><circle cx="12" cy="15" r="5.5"/>',
  crop: '<path d="M7 2.5V17h14.5M2.5 7H17v14.5"/>',
  retouch: '<path d="M8.6 19.6l11-11a3 3 0 00-4.2-4.2l-11 11a3 3 0 004.2 4.2z"/><path d="M8.8 11l4.2 4.2"/>',
  object: '<path d="M12 3.5c5 0 8.5 2.7 8.5 6.4S17 16.500 12 16.500 3.500 13.600 3.500 9.900 7 3.500 12 3.500z" stroke-dasharray="3 3.200"/><path d="M8.500 16c-1.800.6-2.300 3 .2 3.300 1.600.2 2.300 1 1.800 2.200"/>',
  save: '<path d="M12 4v11M7.5 11l4.5 4.5 4.5-4.5M5 20h14"/>',
  eye: '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.8"/>',
  wand: '<path d="M5 19L15 9M17.5 3v4M15.5 5h4M7 4v3M5.5 5.5h3M19 12v3M17.5 13.5h3"/>',
  turnL: '<path d="M4 5v5h5"/><path d="M4.5 10a8 8 0 11-.3 4.5"/>',
  turnR: '<path d="M20 5v5h-5"/><path d="M19.5 10a8 8 0 10.3 4.5"/>',
  flip: '<path d="M12 3v18M9 7L3.5 17H9zM15 7l5.5 10H15z"/>',
  look: '<circle cx="10.5" cy="10.5" r="6.5"/><path d="M15.5 15.5L21 21"/>',
  light: '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6L7 7M17 17l1.4 1.4M18.4 5.6L17 7M7 17l-1.4 1.4"/>',
  color: '<path d="M12 3.5s6.5 6.7 6.5 11a6.5 6.5 0 01-13 0c0-4.3 6.5-11 6.5-11z"/>',
  detail: '<path d="M12 4l7.5 15h-15zM12 4v15"/>',
  many: '<rect x="3" y="8" width="13" height="12" rx="1.5"/><path d="M7 4.5h12.5a1.5 1.5 0 011.5 1.5V16"/>',
  book: '<path d="M12 6.500C10 5 7 4.500 3.500 4.500v13c3.500 0 6.500.5 8.500 2 2-1.500 5-2 8.500-2v-13c-3.500 0-6.500.5-8.500 2zM12 6.500v13"/>',
  drop: '<path d="M14 6l4 4M12.500 7.500l4 4L8 20H4v-4zM15 5l1.500-1.500a2.100 2.100 0 013 0l1 1a2.100 2.100 0 010 3L19 9"/>',
  star: '<path d="M12 3.6l2.6 5.300 5.800.8-4.200 4.100 1 5.800-5.200-2.700-5.200 2.700 1-5.800-4.200-4.100 5.800-.8z"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  minus: '<path d="M5 12h14"/>',
};
export const icon = (n) => `<svg class="i" viewBox="0 0 24 24" aria-hidden="true">${P[n]}</svg>`;

let toastTimer;
export function toast(msg, action, fn) {
  const t = $('#toast');
  t.innerHTML = `<span>${esc(msg)}</span>${action ? `<button>${esc(action)}</button>` : ''}`;
  if (action) $('button', t).onclick = () => { t.classList.remove('on'); fn(); };
  t.classList.add('on');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.remove('on'), action ? 7000 : 3500);
}

export const hush = () => $('#toast').classList.remove('on');

// choices: [{ id, label, note?, main? }]. Resolves to the id, or null when dismissed.
export function ask(title, body, choices) {
  const d = $('#dlg');
  const big = choices.some((c) => c.note);
  d.innerHTML = `<h2>${esc(title)}</h2>${body ? `<p>${esc(body)}</p>` : ''}<div class="${big ? 'rows' : 'btns'}">${choices.map((c) =>
    `<button data-id="${c.id}" class="${big ? 'row' : c.main ? 'primary' : 'quiet'}">${big ? `${c.icon ? icon(c.icon) : ''}<span><b>${esc(c.label)}</b><small>${esc(c.note)}</small></span>` : esc(c.label)}</button>`).join('')}</div>${big ? '<div class="btns"><button data-id="" class="quiet">Cancel</button></div>' : ''}`;
  return new Promise((done) => {
    let out = null;
    d.onclick = (e) => { const b = e.target.closest('button'); if (b) { out = b.dataset.id || null; d.close(); } else if (e.target === d) d.close(); };
    d.onclose = () => { d.innerHTML = ''; done(out); };
    d.showModal();
    ($('.primary', d) || $('button', d)).focus();
  });
}
export const oops = (e) => { console.error(e); toast(String(e?.message || e)); };

// Header: back button, title text, tool buttons.
export function bar({ back, onBack, where = '', tools = '' }) {
  const b = $('#back');
  b.hidden = !back;
  b.disabled = false;
  b.innerHTML = back ? icon('back') + esc(back) : '';
  b.onclick = onBack || null;
  $('#where').innerHTML = where;
  $('#barTools').innerHTML = tools;
}

// Everything that touches files or full-size photos happens in Rust.
const { core, event } = window.__TAURI__, run = core.invoke;
let progress = null;
event.listen('progress', (e) => progress?.(...e.payload));
export const on = event.listen;
export const api = {
  pickFolder: () => run('pick_folder'), scan: (dir) => run('scan', { dir }), pickPhotos: (many) => run('pick_photos', { many }), dropped: (path) => run('dropped', { path }), pickDestination: () => run('pick_destination'),
  hasBin: (dir) => run('has_bin', { dir }), keepOnPC: (name) => run('keep_on_pc', { name }), trash: (paths) => run('trash', { paths }), erase: (paths) => run('erase', { paths }),
  move: (paths, dest, own) => run('move_photos', { paths, dest, own }), putBack: (pairs) => run('put_back', { pairs }), show: (path) => run('show', { path }), dims: (path) => run('dims', { path }),
  openPhoto: (path) => run('open_photo', { path }), closePhoto: () => run('close_photo'), setFixes: (fixes) => run('set_fixes', { fixes }), snap: (points) => run('snap', { points }), findObject: (turn) => run('find_object', { turn }), smartBrush: (points, width) => run('smart_brush', { points, width }), reveal: (on) => run('reveal', { on }), autoStyle: () => run('auto_style'),
  setMask: (bytes) => run('set_mask', bytes), save: (edit, mode, name) => run('save', { edit, mode, name }), fixAll: (paths, edit, style) => run('fix_all', { paths, edit, style }), stop: () => run('stop'),
  guides: () => run('open_guides'), guideTry: (what) => run('guide_try', { what }),
  setDirty: (v) => run('set_dirty', { on: v }), win: (act) => run('win', { act }), onProgress: (fn) => { progress = fn; },
};
