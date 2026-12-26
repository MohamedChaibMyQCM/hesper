/* Hesper artwork. Everything is made of points lit by one star: the closer to the star, the brighter and warmer. */
const Art = (() => {
  const DUSK = [[253, 186, 116], [249, 168, 212], [192, 132, 252], [129, 140, 248]];
  const mix = t => { t = Math.max(0, Math.min(.9999, t)) * 3; const i = t | 0, f = t - i; return DUSK[i].map((c, k) => Math.round(c + (DUSK[i + 1][k] - c) * f)); };
  const rng = s => () => (s = Math.imul(s ^ s >>> 15, 2246822519) + 1 | 0, ((s ^ s >>> 13) >>> 0) / 4294967296);
  /* draw a shape on a hidden canvas, return the points that fall inside it */
  function points(W, H, step, paint, jitter = .22, seed = 7) {
    const k = 1, c = document.createElement('canvas'); c.width = W * k; c.height = H * k;
    const g = c.getContext('2d', { willReadFrequently: true }); g.fillStyle = g.strokeStyle = '#fff'; paint(g);
    const d = g.getImageData(0, 0, c.width, c.height).data, out = [], r = rng(seed);
    for (let y = step / 2, row = 0; y < H; y += step * .87, row++) for (let x = (row % 2 ? step : step / 2); x < W; x += step) {
      const a = d[((y | 0) * c.width + (x | 0)) * 4 + 3] / 255, l = d[((y | 0) * c.width + (x | 0)) * 4] / 255;
      if (a > .35) out.push([x + (r() - .5) * step * jitter * 2, y + (r() - .5) * step * jitter * 2, l * a, r()]);
    }
    return out;
  }
  function put(g, pts, r, light) { for (const p of pts) { const [t, a] = light(p); if (a < .02) continue; const c = mix(t); g.fillStyle = `rgba(${c},${Math.min(1, a)})`; g.beginPath(); g.arc(p[0], p[1], r * (.75 + p[3] * .5), 0, 7); g.fill(); } }
  function star(g, x, y, r, halo = 9) {
    const q = g.createRadialGradient(x, y, 0, x, y, r * halo); q.addColorStop(0, 'rgba(251,146,60,.5)'); q.addColorStop(.25, 'rgba(244,114,182,.17)'); q.addColorStop(1, 'rgba(168,85,247,0)');
    g.fillStyle = q; g.beginPath(); g.arc(x, y, r * halo, 0, 7); g.fill(); g.fillStyle = '#FFF4EA'; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill();
  }
  /* a curved horizon made of rings of points */
  function horizon(g, W, H, top, o = {}) {
    const r = rng(o.seed || 3), R = W * (o.R || 1.5), cx = W * (o.cx ?? .5), sx = W * (o.sx ?? .5), n = o.rings || 26, s = o.s || 1;
    for (let i = 0; i < n; i++) { const q = i / n, y0 = top + Math.pow(q, 1.55) * (H - top) * 1.05, cnt = Math.round(W / (5.5 * s) * (1 - q * .45));
      for (let j = 0; j < cnt; j++) { const x = (j + r() * .9) / cnt * W, y = y0 + R - Math.sqrt(Math.max(0, R * R - (x - cx) ** 2)) + (r() - .5) * 5 * s, d = Math.abs(x - sx) / W;
        const a = (1 - q * .72) * Math.exp(-d * d * (o.fall || 3)) * (.25 + r() * .75) * (o.a || .8), c = mix(d * 1.25 + q * .55); g.fillStyle = `rgba(${c},${a})`; g.beginPath(); g.arc(x, y, (.6 + q * 1.5) * s, 0, 7); g.fill(); } }
  }
  function thread(g, path, w) { g.lineCap = 'round'; g.lineWidth = w * 5; g.globalAlpha = .16; path(); g.stroke(); g.globalAlpha = 1; g.lineWidth = w; path(); g.stroke(); }
  const rr = (g, x, y, w, h, r) => { g.beginPath(); g.roundRect(x, y, w, h, r); };

  /* ---------- the opening: the name, lit by its own star ---------- */
  function hero(cv, small) {
    const dpr = Math.min(2, devicePixelRatio || 1), W = cv.clientWidth, H = cv.clientHeight; cv.width = W * dpr; cv.height = H * dpr;
    const vw = small ? Logo.W : 3002, sc = small ? Math.min(W * .5 / Logo.W, H * .56 / Logo.C) : Math.min((W - Math.max(48, W * .16)) / 3002, H * .54 / Logo.C), x0 = (W - vw * sc) / 2, base = H * (small ? .8 : .74);
    const sx = x0 + Logo.W / 2 * sc, sy = base - Logo.C / 2 * sc, step = small ? 4.2 : Math.max(2.4, sc * 11);
    const pts = points(W, H, step, g => { g.translate(x0, base); g.scale(sc, sc); g.fill(new Path2D(Logo.sides)); if (!small) { g.translate(Logo.W + 66, 0); g.fill(new Path2D(Logo.ESPER)); } }, .16);
    const far = small ? H * .7 : W * .86, D = pts.map(p => Math.hypot(p[0] - sx, p[1] - sy) / far);
    const bg = document.createElement('canvas'); bg.width = cv.width; bg.height = cv.height; const b = bg.getContext('2d'); b.scale(dpr, dpr);
    const s = b.createRadialGradient(sx, base, 0, sx, base, W * .62); s.addColorStop(0, 'rgba(251,146,60,.17)'); s.addColorStop(.3, 'rgba(244,114,182,.09)'); s.addColorStop(1, 'rgba(99,102,241,0)'); b.fillStyle = s; b.fillRect(0, 0, W, H);
    const q = rng(11); for (let i = 0; i < W * H / 7500; i++) { b.fillStyle = `rgba(236,238,246,${q() * .35})`; b.beginPath(); b.arc(q() * W, q() * base * .95, q() * .9 + .2, 0, 7); b.fill(); }
    horizon(b, W, H, base + 4, { sx: sx / W, cx: sx / W, R: small ? 3 : 2.6, fall: small ? 2 : 2.2, a: .9, rings: 24, s: small ? .8 : 1 });
    const g = cv.getContext('2d');
    return function frame(t) { /* t: 0 dark, 1 fully lit */
      g.setTransform(1, 0, 0, 1, 0, 0); g.clearRect(0, 0, cv.width, cv.height); g.globalAlpha = .25 + .75 * Math.min(1, t * 1.4); g.drawImage(bg, 0, 0); g.globalAlpha = 1; g.setTransform(dpr, 0, 0, dpr, 0, 0);
      const wave = t * 1.5;
      for (let i = 0; i < pts.length; i++) { const p = pts[i], d = D[i], on = Math.max(0, Math.min(1, (wave - d) * 6)), crest = Math.max(0, 1 - Math.abs(wave - d) * 9) * (t < 1 ? 1 : 0), c = mix(d * 1.02), a = .3 + on * (.78 - d * .24) * (.62 + p[3] * .38); g.fillStyle = crest > .05 ? `rgba(255,244,234,${Math.min(1, a + crest * .6)})` : `rgba(${c},${a})`; const r = step * .36 * (.8 + p[3] * .35); g.fillRect(p[0] - r, p[1] - r, r * 2, r * 2); }
      star(g, sx, sy, sc * (62 + 22 * Math.min(1, t * 3)), 5 + Math.min(1, t * 3) * 2);
    };
  }

  /* ---------- posters, 1240 x 1754 units ---------- */
  function screen(g, x, y, w, h, step, sy = .52) {
    const c = document.createElement('canvas'); c.width = w; c.height = h; const k = c.getContext('2d'); k.fillStyle = '#0B0A14'; k.fillRect(0, 0, w, h);
    const cx = w * .5, cy = h * sy, pts = points(w, h, step, q => q.fillRect(0, 0, w, h), .3, 5), R = Math.hypot(w, h) * .6;
    put(k, pts, step * .3, p => { const d = Math.hypot(p[0] - cx, p[1] - cy) / R, land = p[1] > h * .66 + Math.sin(p[0] / w * 7 + 1) * h * .05 + Math.sin(p[0] / w * 17) * h * .02; return land ? [.55 + d * .6, .16 + p[3] * .12] : [d * 1.5, Math.max(.04, 1.05 - d * 1.75) * (.45 + p[3] * .55)]; });
    star(k, cx, cy, Math.max(5, w * .012), 8); g.drawImage(c, x, y);
  }
  const P = {
    1(g, W, H) {
      const lx = 190, ly = 430, lw = 860, lh = 520; screen(g, lx + 16, ly + 16, lw - 32, lh - 32, 8);
      put(g, points(W, H, 6.5, q => { q.lineWidth = 15; rr(q, lx, ly, lw, lh, 26); q.stroke(); q.beginPath(); q.moveTo(lx - 50, ly + lh + 22); q.lineTo(lx + lw + 50, ly + lh + 22); q.lineTo(lx + lw + 118, ly + lh + 74); q.lineTo(lx - 118, ly + lh + 74); q.fill(); }), 2.1, p => [Math.hypot(p[0] - 620, p[1] - 700) / 760, .9 - Math.hypot(p[0] - 620, p[1] - 700) / 1500]);
      const px = 425, py = 1208, pw = 390, ph = 190; screen(g, px + 8, py + 8, pw - 16, ph - 16, 4.6);
      g.strokeStyle = '#FFE9D6'; thread(g, () => { g.beginPath(); g.moveTo(620, ly + lh + 76); g.bezierCurveTo(620, 1110, 620, 1130, 620, py - 6); }, 2.4);
      put(g, points(W, H, 4.4, q => { q.lineWidth = 9; rr(q, px, py, pw, ph, 24); q.stroke(); }), 1.5, p => [.1 + Math.abs(p[0] - 620) / 420, .95]);
    },
    2(g, W, H) {
      horizon(g, W, H, 1560, { sx: .33, R: 4, fall: 3, a: 1, s: 1.9, rings: 9 });
      const r = rng(23), B = []; let x = -20; while (x < W) { const w = 90 + r() * 110, h = 260 + r() * 520; B.push([x, 1575 - h, w, h]); x += w + 10; }
      const home = B.find(b => b[0] + b[2] > 380), hc = Math.max(2, Math.round(home[2] / 32)); home[1] = 905; home[3] = 670; const hx = home[0] + home[2] / hc * 1.5, hy = 905 + 26 + 46 * 2; for (const [bx, by, bw, bh] of B) { const cols = Math.max(2, Math.round(bw / 32)), cw = bw / cols; for (let j = 0; j * 46 < bh - 30; j++) for (let i = 0; i < cols; i++) { const wx = bx + i * cw + cw / 2, wy = by + 26 + j * 46, d = Math.hypot(wx - hx, wy - hy) / 1000, a = .17 + r() * r() * .4 + Math.max(0, .5 - d * 1.4) * .7; if (d < .01) continue; put(g, points(24, 30, 5, q => q.fillRect(2, 2, 20, 26), .1).map(p => [p[0] + wx - 12, p[1] + wy - 15, 1, p[3]]), 1.6, () => [.25 + d * 1.1, a]); } }
      put(g, points(60, 66, 4.6, q => q.fillRect(4, 4, 52, 58), .08).map(p => [p[0] + hx - 30, p[1] + hy - 33, 1, p[3]]), 2.3, () => [.02, 1]); star(g, hx, hy, 8, 17);
      g.strokeStyle = '#FFE9D6'; thread(g, () => { g.beginPath(); g.moveTo(hx, hy); g.bezierCurveTo(470, 640, 760, 820, 830, 610); g.bezierCurveTo(880, 460, 1010, 500, 1052, 560); }, 2.4); star(g, 1052, 560, 7, 11);
    },
    3(g, W, H) {
      const cy = 1130; g.strokeStyle = '#FFE9D6'; 
      put(g, points(W, H, 8.2, q => { q.beginPath(); q.moveTo(330, 900); q.bezierCurveTo(420, 850, 500, 880, 540, 905); q.lineTo(700, 905); q.bezierCurveTo(740, 880, 820, 850, 910, 900); q.bezierCurveTo(1030, 980, 1120, 1310, 1070, 1420); q.bezierCurveTo(1010, 1510, 890, 1400, 810, 1270); q.lineTo(430, 1270); q.bezierCurveTo(350, 1400, 230, 1510, 170, 1420); q.bezierCurveTo(120, 1310, 210, 980, 330, 900); q.fill();
        q.globalCompositeOperation = 'destination-out'; const o = (x, y, r) => { q.beginPath(); q.arc(x, y, r, 0, 7); q.fill(); }; o(500, 1170, 66); o(740, 1170, 66); [[905, 985], [905, 1085], [855, 1035], [955, 1035]].forEach(b => o(b[0], b[1], 29)); q.fillRect(317, 980, 36, 116); q.fillRect(277, 1020, 116, 36);
        q.globalCompositeOperation = 'source-over'; o(500, 1170, 40); o(740, 1170, 40); }, .14), 2.9, p => { const d = Math.hypot(p[0] - 620, p[1] - 960) / 640; return [d * 1.05, 1.02 - d * .62]; });
      thread(g, () => { g.beginPath(); g.moveTo(620, 960); g.bezierCurveTo(620, 760, 330, 800, 400, 640); g.bezierCurveTo(460, 520, 800, 660, 850, 540); g.bezierCurveTo(880, 470, 960, 470, 1010, 496); }, 2.6); star(g, 620, 960, 11, 11); star(g, 1010, 496, 7, 10);
    },
    4(g, W, H) {
      horizon(g, W, H, 1290, { sx: .5, R: 1.15, fall: 2, a: 1.5, s: 2.1, rings: 26 });
      const r = rng(41), sx = 620, sy = 900; for (let k = 0; k < 2; k++) { const x = k ? 830 : 410; put(g, points(W, H, 7.6, q => q.fillRect(x - 46, 540, 92, 758), .16, 9 + k), 2.7, p => { const d = Math.hypot(p[0] - sx, p[1] - sy) / 520; return [d * 1.1 - .1, 1.1 - d * .8]; }); }
      star(g, sx, sy, 62, 6);
    },
  };
  const COPY = { 1: ['Same computer.', 'Different chair.', 'الحاسوب نفسه. كرسيّ آخر.'], 2: ['You went out.', 'It stayed on.', 'خرجتَ أنت، وبقي هو يعمل.'], 3: ['Play here.', 'Render there.', 'العب هنا. والمعالجة هناك.'], 4: ['One star, seen', 'from two places.', 'نجم واحد، يُرى من مكانين.'] };
  async function poster(cv, n, W = 1240) {
    await Promise.all([document.fonts.load('600 40px Hanken'), document.fonts.load('500 40px Plex', 'نجم')]);
    const H = 1754, k = W / 1240; cv.width = W; cv.height = Math.round(H * k); const g = cv.getContext('2d'); g.scale(k, k); g.fillStyle = '#07080E'; g.fillRect(0, 0, 1240, H);
    P[n](g, 1240, H); const [a, b, ar] = COPY[n]; g.textBaseline = 'alphabetic'; g.fillStyle = '#F1F2F6'; g.font = '600 112px Hanken'; g.letterSpacing = '-3.6px'; g.fillText(a, 84, 180); g.fillText(b, 84, 294); g.letterSpacing = '0px'; g.font = '500 40px Plex'; g.fillStyle = '#C3C6D4'; g.direction = 'rtl'; g.textAlign = 'left'; g.fillText(ar, 88, 366); g.direction = 'ltr';
    const f = g.createLinearGradient(0, 1560, 0, 1700); f.addColorStop(0, 'rgba(7,8,14,0)'); f.addColorStop(1, 'rgba(7,8,14,.94)'); g.fillStyle = f; g.fillRect(0, 1560, 1240, 200);
    const im = s => new Promise(r => { const [, , w, h] = s.match(/viewBox="([^"]+)"/)[1].split(' ').map(Number), i = new Image; i.onload = () => r(i); i.src = 'data:image/svg+xml,' + encodeURIComponent(s.replace('<svg ', `<svg width="1200" height="${1200 * h / w}" `)); });
    g.drawImage(await im(Logo.word('#ECEEF6')), 88, 1634, 218, 65); const e = await im(Logo.eosia('#ECEEF6')); g.drawImage(e, 1240 - 88 - 150, 1657, 150, 25);
  }
  return { hero, poster, COPY };
})();
