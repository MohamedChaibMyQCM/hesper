{
  const $ = s => document.querySelector(s), still = matchMedia('(prefers-reduced-motion:reduce)').matches;
  document.querySelectorAll('[data-l]').forEach(e => { e.innerHTML = Logo[e.dataset.l](e.dataset.l === 'icon' ? undefined : e.dataset.ink || '#ECEEF6', e.dataset.one); });

  /* opening */
  const cv = $('#hero'); let raf = 0, w0 = 0;
  const light = play => { cancelAnimationFrame(raf); const f = Art.hero(cv, cv.clientWidth < 640); if (still || !play) return f(1); const t0 = performance.now(); const tick = n => { const t = Math.min(1, (n - t0) / 1900); f(t * (2 - t)); if (t < 1) raf = requestAnimationFrame(tick); }; f(0); raf = requestAnimationFrame(tick); };
  const sized = new ResizeObserver(() => { const k = cv.clientWidth + 'x' + cv.clientHeight; if (k !== w0) { const first = !w0; w0 = k; light(first); } }); sized.observe(cv);

  /* the H as a connection line */
  let gid = 0;
  const signal = (wide, s) => { const W = wide ? 600 : 65, h = wide ? 160 : 96, sw = wide ? 20 : 12, r = wide ? 19 : 11.5, b = wide ? 8 : 7, c = W / 2, m = h / 2, id = 'sg' + ++gid;
    return `<svg class="sg" data-s="${s}" viewBox="0 0 ${W} ${h}" fill="none" aria-hidden="true"><defs><linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#F472B6"/><stop offset="1" stop-color="#FB923C"/></linearGradient></defs><g stroke-width="${b}"><path class="arm" pathLength="1" d="M${sw} ${m}H${c}"/><path class="arm" pathLength="1" d="M${W - sw} ${m}H${c}"/></g><rect class="stem home" width="${sw}" height="${h}"/><rect class="stem" x="${W - sw}" width="${sw}" height="${h}"/><circle class="star" cx="${c}" cy="${m}" r="${r}" fill="url(#${id})"/><circle class="ring" cx="${c}" cy="${m}" r="${wide ? 20 : 9}" stroke="#C084FC" stroke-width="${b}"/></svg>`; };
  const S = { rest: ['Ready', 'Two sides and a light. Home is on and waiting.'], direct: ['Direct', 'A line joins them. Your two devices talk to each other.'], relay: ['Relay', 'The line passes through a ring: a server is helping. It can be slower.'], re: ['Reconnecting', 'Both sides reach out. Your game or work stays open at home.'], off: ['Offline', 'The light is gone. The home computer can’t be reached.'] };
  $('#sig').innerHTML = signal(true, 'direct');
  $('#opts').innerHTML = Object.entries(S).map(([k, [n, d]]) => `<button data-k="${k}" aria-pressed="false"><i style="width:44px">${signal(false, k)}</i><span><b>${n}</b>${d}</span></button>`).join('');
  const pick = k => { $('#sig svg').dataset.s = k; $('#sigt').textContent = `Home and you: ${S[k][0].toLowerCase()}`; document.querySelectorAll('#opts button').forEach(b => b.setAttribute('aria-pressed', b.dataset.k === k)); };
  $('#opts').onclick = e => { const b = e.target.closest('button'); if (b) pick(b.dataset.k); }; pick('direct');

  /* colours */
  $('#sw').innerHTML = [['Night', '#07080E', '#F1F2F6'], ['Text', '#F1F2F6', '#07080E'], ['Ember', '#FB923C', '#07080E'], ['Rose', '#F472B6', '#07080E'], ['Violet', '#A855F7', '#07080E'], ['Indigo', '#6366F1', '#FFFFFF'], ].map(([n, h, t]) => `<button data-h="${h}" style="background:${h};color:${t}"><b>${n}</b><span>${h}</span></button>`).join('');
  $('#sw').onclick = async e => { const b = e.target.closest('button'); if (!b) return; const s = b.querySelector('span'); try { await navigator.clipboard.writeText(b.dataset.h); s.textContent = 'Copied'; } catch { s.textContent = 'Copy it by hand: ' + b.dataset.h; } setTimeout(() => s.textContent = b.dataset.h, 1600); };

  /* concept app */
  $('#pcs').innerHTML = signal(true, 'rest'); let on = false, tm = 0, mode = 'Game';
  const M = { Game: ['2560 × 1600', '120 fps', '48 Mbps'], Work: ['2560 × 1600', '60 fps', '22 Mbps'], Both: ['2560 × 1600', '90 fps', '35 Mbps'] };
  const stats = () => { const v = on ? M[mode] : ['–', '–', '–']; $('#ms').textContent = on ? '21' : '–'; $('#path').textContent = on ? 'Direct' : 'Not connected'; $('#st').innerHTML = ['Picture', 'Frame rate', 'Data'].map((l, i) => `<div><dt>${l}</dt><dd>${v[i]}</dd></div>`).join(''); }; stats();
  $('#go').onclick = () => { clearTimeout(tm); const s = $('#pcs svg'), b = $('#go'), t = $('#pct'); if (on || s.dataset.s === 're') { on = false; s.dataset.s = 'rest'; b.textContent = 'Connect'; b.className = 'btn'; t.textContent = 'On and ready'; return stats(); }
    s.dataset.s = 're'; t.textContent = 'Connecting'; b.textContent = 'Cancel'; b.className = 'btn ghost'; tm = setTimeout(() => { on = true; s.dataset.s = 'direct'; t.textContent = 'Connected directly'; b.textContent = 'Disconnect'; stats(); }, still ? 0 : 1500); };
  $('#modes').onclick = e => { const b = e.target.closest('button'); if (!b) return; mode = b.textContent; $('#modes').querySelectorAll('button').forEach(x => x.setAttribute('aria-pressed', x === b)); stats(); };

  /* wording */
  $('#say').innerHTML = [['Use your home PC from anywhere.', 'Unleash limitless cloud computing.'], ['Your game is still running at home.', 'Session persistence enabled.'], ['Connected through a relay. It may feel slower.', 'NAT traversal failed.'], ['Your home computer is asleep. Wake it?', 'Error: host unreachable.']].map(([a, b]) => `<div><b>${a}</b><s aria-label="Not: ${b}">${b}</s></div>`).join('');

  const wall = $('.wall'); wall.onkeydown = e => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d) { e.preventDefault(); wall.scrollBy({ left: d * wall.clientWidth * .4, behavior: still ? 'auto' : 'smooth' }); } };
}
