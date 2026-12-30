// node tests/smoke.mjs <app built with --features smoke> <work folder> [real]   "real" uses the computer's own Trash. Made-up photos only.
import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs'; import path from 'node:path'; import assert from 'node:assert/strict';
const [exe, out, real] = process.argv.slice(2), base = path.resolve(out), dir = path.join(base, 'photos'), J = path.join, py = process.platform === 'win32' ? 'python' : 'python3';
fs.mkdirSync(base, { recursive: true }); execFileSync(py, [J(import.meta.dirname, 'fixtures.py'), dir]);
execFileSync(py, ['-c', `import sys
from PIL import Image,ImageDraw
i=Image.new('RGB',(3000,2000),(255,255,255));d=ImageDraw.Draw(i);d.ellipse((900,800,2100,1200),fill=(253,253,253));d.rectangle((0,1800,3000,2000),fill=(90,110,70));i.save(sys.argv[1],quality=97)`, J(dir, 'hidden.jpg')]);
let heic = ''; if (process.platform === 'darwin') { heic = J(dir, 'phone.heic'); execFileSync('sips', ['-s', 'format', 'heic', J(dir, 'Trip', 'IMG_1.jpg'), '--out', heic]); }
const script = J(base, 'script.js'), result = J(base, 'result.txt'), pick = J(dir, 'pick.txt'); fs.rmSync(result, { force: true }); fs.writeFileSync(pick, '');
fs.writeFileSync(script, `const SMOKE = ${JSON.stringify({ dir: dir.replaceAll('\\', '/'), heic })};\n${fs.readFileSync(J(import.meta.dirname, 'smoke.js'), 'utf8')}`);
const env = { ...process.env, SELENIUM_SMOKE: script, SELENIUM_SMOKE_OUT: base, SELENIUM_TEST_PICK: pick, SELENIUM_TEST_PICTURES: J(dir, 'Pictures'), SELENIUM_TEST_PROFILE: J(dir, 'profile') }; if (!real) env.SELENIUM_TEST_BIN = J(dir, 'Bin');
const app = spawn(path.resolve(exe), [], { env, stdio: 'inherit' }), t = Date.now(); let gone = false; app.on('exit', () => { gone = true; });
while (!fs.existsSync(result) && !gone && Date.now() - t < 150000) await new Promise((r) => setTimeout(r, 200));
await new Promise((r) => setTimeout(r, 800)); app.kill(); const text = fs.existsSync(result) ? fs.readFileSync(result, 'utf8') : 'FAILED the app never answered'; console.log(text);
if (!text.endsWith('PASSED') || text.includes('page error')) process.exit(1);
const saw = text.match(/preview (.*)/)[1].split(',').map(Number), got = execFileSync(py, ['-c', 'import sys;from PIL import Image;i=Image.open(sys.argv[1]);print(*i.getpixel((1500,1180)),*i.getpixel((1500,1000)),*i.getpixel((1500,400)))', J(dir, 'Moved.jpg')]).toString().trim().split(' ').map(Number);
saw.forEach((v, i) => assert.ok(Math.abs(v - got[i]) < 8, `saved ${got} but showed ${saw}`)); console.log('  ok saved file matches the preview');
// What was really on the screen: a blank window has almost no bright spots.
const seen = ['home', 'sort', 'styles', 'final', 'hidden', 'out', 'guides'].map((n) => J(base, `${n}.png`)).filter((f) => fs.existsSync(f));
if (process.platform !== 'win32') assert.equal(seen.length, 7, `screenshots ${seen}`);
if (seen.length) {
  const lit = JSON.parse(execFileSync(py, [J(import.meta.dirname, 'lit.py'), ...seen]).toString()); console.log(`  lit ${lit}`);
  seen.forEach((f, i) => assert.ok(lit[i] > 0.03, `${path.basename(f)} is blank`)); console.log('  ok every screen really shows');
}
const names = [text.match(/trashed (.*)/)[1], 'IMG_2.jpg', 'hidden.jpg'], bin = real ? (process.platform === 'darwin' ? J(process.env.HOME, '.Trash') : J(process.env.XDG_DATA_HOME || J(process.env.HOME, '.local/share'), 'Trash/files')) : env.SELENIUM_TEST_BIN;
try { const list = fs.readdirSync(bin); for (const n of names) assert.ok(list.some((f) => f.startsWith(path.parse(n).name)), `${n} is not in the Trash: ${list}`); console.log('  ok all three originals are in the Trash'); } catch (e) { if (e.code === 'EPERM') console.log('  macOS does not let the test look inside the Trash'); else throw e; }
console.log('smoke PASSED');
