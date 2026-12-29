// node src/posters/build.mjs <out folder> [--width 3508] [--samples 300] [--pdf] [--words] [1 2 …]   needs Blender 5.2, Chrome and Python with Pillow
// Renders the scenes, adds a fine grain, then the words and the logo. --words keeps the renders that are already there.
import fs from 'node:fs'; import path from 'node:path'; import { execFileSync, spawnSync } from 'node:child_process';
const a = process.argv.slice(2), opt = (n, d) => { const i = a.indexOf('--' + n); return i < 0 ? d : a.splice(i, 2)[1]; }, flag = n => { const i = a.indexOf('--' + n); return i >= 0 && !!a.splice(i, 1); };
const width = +opt('width', 3508), samples = opt('samples', '300'), pdf = flag('pdf'), words = flag('words'), out = path.resolve(a.shift()), here = import.meta.dirname, ids = a.length ? a : [...Array(10)].map((_, i) => `${i + 1}`);
const chrome = 'C:/Program Files/Google/Chrome/Application/chrome.exe', blender = 'C:/Program Files/Blender Foundation/Blender 5.2/blender.exe', url = f => 'file:///' + f.replace(/\\/g, '/').replace(/ /g, '%20'), raw = path.join(out, 'raw');
fs.mkdirSync(raw, { recursive: true });
if (!words) { const r = spawnSync(blender, ['-b', '--factory-startup', '--python-exit-code', '1', '-P', path.join(here, 'scenes.py'), '--', raw, String(width), samples, ...ids], { encoding: 'utf8', maxBuffer: 1e9 }); process.stdout.write(r.stdout.split('\n').filter(l => /DONE|Error/.test(l)).join('\n') + '\n'); if (r.status) { console.error(r.stderr); process.exit(1); } }
for (const p of ids) {
  const n = p.padStart(2, '0'), pic = path.join(raw, n + '.jpg'), page = `${url(path.join(here, 'poster.html'))}?${new URLSearchParams({ p, pic: url(pic) })}`, profile = path.join(out, 'chrome-' + n);
  execFileSync('python', [path.join(here, 'grain.py'), path.join(raw, n + '.png'), pic]);
  const w = 1000, k = width / w, run = (...x) => execFileSync(chrome, ['--headless=new', '--hide-scrollbars', '--allow-file-access-from-files', `--user-data-dir=${profile}`, '--virtual-time-budget=9000', ...x, page], { stdio: 'ignore' });
  run(`--window-size=${w},${Math.round(w * 1.414)}`, `--force-device-scale-factor=${k}`, `--screenshot=${path.join(out, `hesper-one-light-${n}.png`)}`);
  if (pdf) run('--no-pdf-header-footer', `--print-to-pdf=${path.join(out, `hesper-one-light-${n}.pdf`)}`);
  fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
}
