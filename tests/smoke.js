// Runs inside the app (built with --features smoke) and uses it the way a person would. tests/smoke.mjs starts it and checks the files afterwards.
if (window.top === window) addEventListener('DOMContentLoaded', () => setTimeout(async () => {
  const run = window.__TAURI__.core.invoke, smoke = async (what, value = '') => { if (what === 'shot') await wait(1500); return run('smoke', { what, value }); }, $ = (s) => document.querySelector(s), log = [], ok = (m) => log.push(`  ok ${m}`), wait = (ms) => new Promise((r) => setTimeout(r, ms));
  addEventListener('error', (e) => log.push(`  page error: ${e.message}`)); addEventListener('unhandledrejection', (e) => log.push(`  page error: ${e.reason}`));
  const until = async (f, what, ms = 20000) => { const t = Date.now(); for (;;) { const v = await f(); if (v) return v; if (Date.now() - t > ms) throw new Error(`timed out: ${what} | toast: ${$('#toast')?.textContent}`); await wait(40); } };
  const need = (v, m) => { if (!v) throw new Error(m); }, click = async (s) => { (await until(() => $(s), s)).click(); await wait(60); }, toast = (t) => until(() => $('#toast').textContent.includes(t), `toast ${t}`), key = (k) => document.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true }));
  const slide = (id, v) => { const e = $(`#${id}`); e.value = v; e.dispatchEvent(new Event('input')); e.dispatchEvent(new Event('change')); };
  const canvas = (c, x, y) => { const t = document.createElement('canvas'); t.width = c.width; t.height = c.height; t.getContext('2d').drawImage(c, 0, 0); return [...t.getContext('2d').getImageData(c.width * x, c.height * y, 1, 1).data]; };
  const pixel = async (x, y) => { await wait(20); const p = await frame(x, y); need(p[3] === 255, 'nothing was drawn'); return p; }, frame = (x, y) => new Promise((r) => { requestAnimationFrame(() => r(canvas($('#cv'), x, y))); $('#zi').click(); $('#pct').click(); window.dispatchEvent(new Event('resize')); });
  Element.prototype.setPointerCapture = () => {}; // made-up mouse events have no real pointer to hold on to
  const stroke = async (pts) => { const c = $('#cv'), b = c.getBoundingClientRect(), send = (t, [x, y]) => c.dispatchEvent(new PointerEvent(t, { clientX: b.left + b.width * x, clientY: b.top + b.height * y, pointerId: 1, button: 0, bubbles: true })); send('pointerdown', pts[0]); for (const p of pts) { send('pointermove', p); await wait(20); } send('pointerup', pts[pts.length - 1]); };
  const dir = SMOKE.dir, trip = `${dir}/Trip`, open = async (p) => { await smoke('pick', p); await click('#goEdit'); await until(() => $('#style'), 'editor'); await wait(400); };
  try {
    await until(() => $('#goSort'), 'home'); await smoke('shot', 'home');
    // sorting, with the real Trash
    await smoke('pick', trip); await click('#goSort'); await click('#dlg [data-id=no]'); await until(() => $('.card.now img')?.naturalWidth > 0, 'first photo'); await smoke('shot', 'sort'); ok('photos show');
    for (let i = 0; i < 10; i++) { key(i === 4 ? 'ArrowLeft' : 'ArrowRight'); await wait(90); }
    await until(() => document.body.dataset.screen === 'finished', 'end of the stack'); await click('[data-act=trash]'); await until(() => $('.tile'), 'grid'); const cut = $('.tile .pic').title; await click('#go'); await until(() => document.body.dataset.screen === 'done', 'removal');
    need(!(await smoke('exists', `${trip}/${cut}`)), `${cut} should be gone`); log.push(`trashed ${cut}`); ok('one photo went to the Trash'); need(!document.querySelector('#bar button:disabled:not([hidden])'), 'window buttons work after removing'); await click('#fin');
    // editing
    await open(`${trip}/IMG_2.jpg`); const before = await pixel(.5, .5); need(before[3] === 255, `picture is drawn ${before}`); await click('#style'); await toast('Picked'); $('#styles').scrollIntoView(); await until(() => $('.styleTile canvas'), 'style pictures'); await wait(300); const after = await pixel(.5, .5); need(document.querySelectorAll('.styleTile').length > 290, 'styles'); await smoke('shot', 'styles'); ok(`hundreds of styles ${before} ${after}`);
    await click('#seeFinal'); await click('#before'); await until(() => $('.old canvas'), 'original'); need($('#split').offsetWidth > 100, 'line to drag'); await smoke('shot', 'final'); await click('#more'); ok('final view with the original');
    await click('#save'); await click('#dlg [data-id=copy]'); await toast('Saved as'); need(await smoke('exists', `${trip}/IMG_2 edited.jpg`), 'copy'); ok('saves a copy');
    await click('#save'); await click('#dlg [data-id=replace]'); await toast('Original replaced'); ok('replaces the original'); await until(() => $('#style'), 'editor again'); await wait(300); await click('#back');
    // marking, and the hidden part
    await open(`${dir}/hidden.jpg`); await click('[data-tool=object]'); await click('#see'); await until(async () => Math.abs((await pixel(.5, .2))[0] - (await pixel(.5, .5))[0]) > 60, 'hidden part to show up'); await smoke('shot', 'hidden'); ok('hidden parts show up');
    slide('size', 6); await stroke(Array.from({ length: 12 }, (_, i) => [.37 + i * .024, .5])); await until(() => $('#unmark'), 'mark'); if (!$('#ants').checked) $('#ants').click(); await until(() => $('#over .ant'), 'moving line');
    const r = $('#over .ant').getBBox(), v = $('#over').viewBox.baseVal, box = [r.x / v.width, r.y / v.height, (r.x + r.width) / v.width, (r.y + r.height) / v.height]; need([.3, .4, .7, .6].every((w, i) => Math.abs(box[i] - w) < .03), `mark is in the right place ${box}`); ok('smart brush');
    slide('out', 90); await wait(300); const rim = await pixel(.5, .59), mid = await pixel(.5, .5), sky = await pixel(.5, .2); need(rim[0] < 190 && mid[0] > rim[0] + 15 && sky[0] > 250, `shading ${rim} ${mid} ${sky}`); await smoke('shot', 'out'); log.push(`preview ${rim.slice(0, 3)},${mid.slice(0, 3)},${sky.slice(0, 3)}`); ok('brought out');
    await click('#save'); await smoke('pick', `${dir}/Moved.jpg`); await click('#dlg [data-id=move]'); await toast('Saved as Moved.jpg'); need(!(await smoke('exists', `${dir}/hidden.jpg`)), 'original gone'); ok('saves elsewhere and deletes the original'); await until(() => $('#style'), 'editor again');
    // photos only the system can read
    if (SMOKE.heic) { const i = new Image(); await new Promise((y, n) => { i.onload = y; i.onerror = () => n(new Error('no HEIC preview')); i.src = `sel://localhost/?p=${encodeURIComponent(SMOKE.heic)}&s=600&v=1`; }); need(i.naturalWidth > 300, 'HEIC size'); ok('HEIC preview'); }
    await click('#guides'); await until(() => smoke('window', 'guide'), 'guides window'); await wait(1500); await smoke('shot', 'guides'); ok('guides open in their own window');
    // closing with unsaved edits asks first
    await click('[data-tool=light]'); slide('bright', 20); await wait(100); await smoke('close'); await until(() => $('#dlg[open]'), 'question before closing'); ok('asks before closing with unsaved edits');
    log.push('PASSED');
  } catch (e) { log.push(`FAILED ${e.message}`); await smoke('shot', 'fail'); }
  await smoke('done', log.join('\n'));
}, 300));
