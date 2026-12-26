/* Hesper logo, drawn from the EOSIA wordmark: its E, its S, its I (twice, for the H) and its dawn dot. */
const Logo = (() => {
  let n = 0;
  const grad = id => `<linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#F472B6"/><stop offset="1" stop-color="#FB923C"/></linearGradient>`;
  const E = x => `<path stroke-linecap="square" d="M${x} 4H${x + 66}M${x} 48H${x + 66}M${x} 92H${x + 66}"/>`;
  const H = `<path stroke-linecap="square" d="M4 4V92M72 4V92"/><path stroke-linecap="round" d="M4 48H22M54 48H72"/>`;
  const S = `<path stroke-linecap="round" d="M305 24C300 8 264 4 254 21C244 38 258 45 278 49C300 54 310 62 304 77C297 94 261 92 252 76"/>`;
  const P = `<path stroke-linecap="square" stroke-linejoin="miter" d="M368 92V4H397A25 25 0 0 1 397 54H368"/>`;
  const R = `<path stroke-linecap="square" stroke-linejoin="miter" d="M604 92V4H633A25 25 0 0 1 633 54H604"/><path stroke-linecap="round" d="M632 54L658 92"/>`;
  const dot = (f, r = 7.5) => `<circle cx="38" cy="48" r="${r}" fill="${f}" stroke="none"/>`;
  const letters = H + E(130) + S + P + E(480) + R;
  const eosia = (ink, f) => `<g fill="none" stroke="${ink}" stroke-width="8"><path stroke-linecap="square" d="M64 96.5H134M64 140.5H134M64 185.5H134M472 97V185"/><path stroke-linecap="round" stroke-linejoin="round" d="M237 95A46 46 0 1 1 236.9 95M401 116C396 100 360 96 350 113C340 130 354 137 374 141C396 146 406 154 400 169C393 186 357 184 348 168M533 186L578 97L625 186"/><circle cx="581" cy="175" r="7.5" fill="${f}" stroke="none"/></g>`;
  const wrap = (vb, body, defs, label) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" role="img" aria-label="${label}"><defs>${defs}</defs>${body}</svg>`;
  const fill = one => { const id = 'hs' + ++n; return one ? [one, ''] : [`url(#${id})`, grad(id)]; };
  return {
    word(ink, one) { const [f, d] = fill(one); return wrap('0 0 662 96', `<g fill="none" stroke="${ink}" stroke-width="8">${letters}${dot(f)}</g>`, d, 'Hesper'); },
    lockup(ink, one) { const [f, d] = fill(one); return wrap('0 0 662 176', `<g fill="none" stroke="${ink}" stroke-width="8">${letters}${dot(f)}</g><g transform="translate(0 138) scale(.36) translate(-60 -92.5)">${eosia(ink, f)}</g>`, d, 'Hesper, by EOSIA'); },
    mark(ink, one) { const [f, d] = fill(one); return wrap('0 0 76 96', `<g fill="none" stroke="${ink}" stroke-width="8">${H}${dot(f)}</g>`, d, 'Hesper'); },
    tiny(ink, one) { const [f, d] = fill(one); return wrap('0 0 16 16', `<g fill="none" stroke="${ink}" stroke-width="2"><path d="M3 2V14M13 2V14"/><circle cx="8" cy="8" r="2" fill="${f}" stroke="none"/></g>`, d, 'Hesper'); },
    eosia(ink, one) { const [f, d] = fill(one); return wrap('60 92.5 570 97', eosia(ink, f), d, 'EOSIA'); },
    icon(rx = 112) { const [f, d] = fill(), b = 'bg' + n; return wrap('0 0 512 512', `<rect width="512" height="512" rx="${rx}" fill="url(#${b})"/><g transform="translate(157 131) scale(2.605)" fill="none" stroke="#ECEEF6" stroke-width="8.6">${H}${dot(f, 8)}</g>`, d + `<radialGradient id="${b}" cx="22%" cy="100%" r="105%"><stop offset="0" stop-color="#3A1D33"/><stop offset=".5" stop-color="#120E1E"/><stop offset="1" stop-color="#07080E"/></radialGradient>`, 'Hesper app icon'); },
  };
})();
if (typeof module !== 'undefined') module.exports = Logo;
