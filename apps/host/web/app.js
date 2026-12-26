'use strict';
// The key arrives after # in the address, which browsers never send anywhere.
if (location.hash.length > 1) {
  sessionStorage.setItem('hesper-key', location.hash.slice(1));
  history.replaceState(null, '', '/');
}
const key = sessionStorage.getItem('hesper-key') || '';
const $ = id => document.getElementById(id);

async function ask(path, method = 'GET', body) {
  const reply = await fetch(path, {
    method,
    headers: { Authorization: `Bearer ${key}` },
    body: body && JSON.stringify(body),
  });
  const data = await reply.json();
  if (!reply.ok) throw Object.assign(new Error(data.error), { status: reply.status });
  return data;
}

const mbps = kbps => (kbps / 1000).toFixed(kbps < 9950 ? 1 : 0);
const percent = share => (share > 0 && share < 0.001 ? '<0.1' : (share * 100).toFixed(share < 0.0995 && share > 0 ? 1 : 0));
const PATH = {
  home: ['your home network', 'Home network'],
  direct: ['a direct, encrypted connection', 'Direct'],
  relay: ['an encrypted relay', 'Relay'],
  unknown: ['', 'Not known'],
};

function setText(id, text) {
  if ($(id).textContent !== text) $(id).textContent = text;
}

function figure(id, value, unit, bad) {
  const dd = $(id);
  dd.textContent = value;
  const small = document.createElement('small');
  small.textContent = ` ${unit}`;
  dd.append(small);
  dd.classList.toggle('bad', !!bad);
}

// The bar between the pillars is the last two minutes of the stream: its
// thickness is the quality that was used. Newest on the right.
function drawFlow(stream) {
  if (!stream) return $('flow').setAttribute('d', '');
  const heights = stream.points.map(p => p.target_kbps);
  heights.push(stream.live.target_kbps);
  if (heights.length === 1) heights.push(heights[0]);
  const top = Math.max(...heights, 1);
  const step = 840 / (heights.length - 1);
  const half = heights.map(h => 6 + 74 * Math.sqrt(h / top));
  const point = (h, i, sign) => `${(30 + i * step).toFixed(1)} ${(120 + sign * h).toFixed(1)}`;
  const upper = half.map((h, i) => point(h, i, -1));
  const lower = half.map((h, i) => point(h, i, 1)).reverse();
  $('flow').setAttribute('d', `M${upper.join('L')}L${lower.join('L')}Z`);
}

function headline(state, stream) {
  if (stream?.state === 'streaming') {
    const over = PATH[stream.path][0];
    return ['Connected', `${stream.now_width} x ${stream.now_height}${over && `, over ${over}`}.`];
  }
  if (stream?.state === 'reconnecting') return ['Reconnecting', 'The connection paused. Hesper is waiting for it to come back.'];
  if (stream) return ['Connecting', 'Your device was accepted. The picture is about to start.'];
  if (!state.engine) {
    return state.pc?.engine === 'running'
      ? ['The Hesper engine is missing', 'You can stream, but quality will not adapt. The installed engine is not the Hesper version.']
      : ['Not ready', 'The streaming engine is not running on this PC.'];
  }
  if (state.advice.some(a => a.level === 'problem')) return ['Almost ready', 'Fix what is below, then connect.'];
  return ['Ready', 'Open Hesper or Moonlight on your phone or laptop and choose this PC.'];
}

function deviceName(state, stream) {
  if (!stream) return '';
  return stream.path === 'relay' && stream.relay ? `Your device, through ${stream.relay.toUpperCase()}` : 'Your device';
}

function showAdvice(list) {
  $('advice-section').hidden = !list.length;
  const text = JSON.stringify(list);
  if ($('advice').dataset.now === text) return;
  $('advice').dataset.now = text;
  $('advice').replaceChildren(...list.map(a => {
    const li = document.createElement('li');
    const what = document.createElement('b');
    const action = document.createElement('small');
    li.className = a.level;
    what.textContent = a.what;
    action.textContent = a.action;
    li.append(what, action);
    return li;
  }));
}

async function answerDevice(body) {
  try {
    await ask('/api/devices', 'POST', body);
    sayDevice('One moment.');
  } catch (e) {
    sayDevice(e.message, true);
  }
  look();
}

function sayDevice(text, bad) {
  setText('device-said', text);
  $('device-said').classList.toggle('bad', !!bad);
}

function field(name, attributes) {
  const label = document.createElement('label');
  const input = Object.assign(document.createElement('input'), attributes);
  label.append(name, input);
  return [label, input];
}

function button(text, attributes) {
  return Object.assign(document.createElement('button'), { type: 'button', textContent: text }, attributes);
}

function waitingDevice(device) {
  const form = document.createElement('form');
  form.className = 'device';
  form.dataset.id = device.id;
  const from = document.createElement('small');
  from.textContent = device.address ? `From ${device.address}` : 'From an unknown address';
  const [numberLabel, number] = field('Number on the device', { className: 'number', inputMode: 'numeric', autocomplete: 'off', maxLength: 4, pattern: '[0-9]{4}', required: true });
  const [nameLabel, name] = field('Name', { value: device.name || 'My device', maxLength: 40, autocomplete: 'off', required: true });
  const refuse = button('Refuse');
  refuse.addEventListener('click', () => answerDevice({ do: 'refuse', id: device.id }));
  form.addEventListener('submit', e => {
    e.preventDefault();
    answerDevice({ do: 'pair', id: device.id, pin: number.value, name: name.value });
  });
  form.append(from, numberLabel, nameLabel, button('Accept', { type: 'submit', className: 'main' }), refuse);
  return form;
}

let answered = ''; // The last answer that was shown.

function showDevices({ waiting, paired, asked, answer }) {
  // Forms stay in place while someone is typing in them.
  $('waiting-section').hidden = !waiting.length;
  const shown = new Map([...$('waiting').children].map(f => [f.dataset.id, f]));
  for (const device of waiting) {
    if (!shown.delete(device.id)) $('waiting').append(waitingDevice(device));
  }
  shown.forEach(form => form.remove());
  for (const b of document.querySelectorAll('#waiting button, #paired button')) b.disabled = !!asked;

  if (asked) answered = '';
  else if (answer && answered !== JSON.stringify(answer)) {
    answered = JSON.stringify(answer);
    sayDevice(answer.ok ? 'Done.' : answer.what, !answer.ok);
  }

  $('paired-section').hidden = !paired;
  if (!paired) return;
  $('no-paired').hidden = !!paired.length;
  const text = JSON.stringify(paired);
  if ($('paired').dataset.now === text) return;
  $('paired').dataset.now = text;
  $('paired').replaceChildren(...paired.map(device => {
    const li = document.createElement('li');
    const name = document.createElement('span');
    name.textContent = device.name || 'Unnamed device';
    const remove = button('Remove');
    remove.setAttribute('aria-label', `Remove ${name.textContent}`);
    remove.addEventListener('click', () => {
      if (confirm(`Remove ${name.textContent}? If it is connected now, it is cut off. It needs a new number to come back.`)) answerDevice({ do: 'forget', id: device.id });
    });
    li.append(name, remove);
    return li;
  }));
}

const length = s => (s < 60 ? `${s} s` : s < 3600 ? `${Math.round(s / 60)} min` : `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`);

function showSessions(list) {
  $('sessions-table').hidden = $('clear').hidden = !list.length;
  $('no-sessions').hidden = !!list.length;
  $('sessions').replaceChildren(...list.map(s => {
    const tr = document.createElement('tr');
    const when = new Date(s.started * 1000).toLocaleString('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
    for (const text of [when, length(s.seconds), PATH[s.path][1], `${mbps(s.average_kbps)} Mbps`, `${percent(s.loss)}%`, `${s.average_rtt_ms} ms`]) {
      tr.insertCell().textContent = text;
    }
    return tr;
  }));
}

function showPc(state) {
  if (!state.pc) return;
  const { pc, network } = state;
  const facts = [
    ['Processor', pc.processor],
    ['Memory', `${pc.memory_gb} GB`],
    ['Graphics', pc.graphics.map(g => g.encodes.length ? `${g.name} (${g.encodes.join(', ')})` : g.name).join(' and ')],
    ['Screen', pc.screens.map(s => `${s.width} x ${s.height}, ${s.hz} Hz`).join(' and ') || 'None'],
    ['Private network', { ready: `Tailscale, ${network.address}`, 'signed-out': 'Tailscale is signed out', off: 'Tailscale is off', 'not-installed': 'Tailscale is not installed' }[network.status] || 'Not known'],
    ['Engine', state.engine ? `Hesper ${state.engine}` : 'Not the Hesper version'],
    ['Hesper', state.version],
  ];
  const text = JSON.stringify(facts);
  if ($('pc').dataset.now === text) return;
  $('pc').dataset.now = text;
  $('pc').replaceChildren(...facts.flatMap(([name, value]) => {
    const dt = document.createElement('dt');
    const dd = document.createElement('dd');
    dt.textContent = name;
    dd.textContent = value;
    return [dt, dd];
  }));
}

// Don't overwrite a choice that is still being saved, or show an answer from before it.
let editing = 0;
let saves = 0;

function showSettings(s) {
  if (editing) return;
  $('adaptive').checked = s.adaptive;
  $('frames').checked = s.adapt_frames;
  $('frames').disabled = !s.adaptive;
  $('awake').checked = s.keep_awake;
  $('clipboard').checked = s.share_clipboard;
  let option = [...$('limit').options].find(o => +o.value === s.limit_kbps);
  if (!option) {
    option = new Option(`${mbps(s.limit_kbps)} Mbps`, s.limit_kbps);
    $('limit').add(option);
  }
  $('limit').value = option.value;
  explainLimit();
}

function explainLimit() {
  const kbps = +$('limit').value;
  // Repair data adds about a fifth on top of the picture.
  setText('limit-help', kbps ? `Uses up to about ${(kbps * 1.2 * 3600 / 8 / 1e6).toFixed(1)} GB an hour.` : 'Your device sets the highest quality. Choose a limit to save mobile data.');
}

function show(state, upToDate) {
  const stream = state.streams.at(-1);
  const [title, explain] = headline(state, stream);
  setText('headline', title);
  setText('explain', explain);
  setText('there', deviceName(state, stream));
  document.title = stream ? `${title} · Hesper` : 'Hesper';
  drawFlow(stream);
  $('figures').hidden = !stream;
  if (stream) {
    const l = stream.live;
    figure('f-rate', mbps(l.target_kbps), 'Mbps');
    figure('f-loss', percent(l.loss), '%', l.loss > 0.05);
    figure('f-delay', l.rtt_ms || '…', 'ms', l.rtt_ms > 120);
    figure('f-fps', Math.round(l.fps), 'fps');
  }
  showAdvice([...(stream?.advice ?? []), ...state.advice]);
  showDevices(state.devices);
  if (upToDate) showSettings(state.settings);
  showSessions(state.sessions);
  showPc(state);
}

async function save(event) {
  editing++;
  saves++;
  explainLimit();
  const said = $({ away: 'saved-away', copying: 'saved-copying' }[event.currentTarget.id] ?? 'saved');
  try {
    await ask('/api/settings', 'PUT', { adaptive: $('adaptive').checked, adapt_frames: $('frames').checked, limit_kbps: +$('limit').value, keep_awake: $('awake').checked, share_clipboard: $('clipboard').checked });
    said.className = '';
    said.textContent = 'Saved.';
  } catch (e) {
    said.className = 'bad';
    said.textContent = e.message;
  }
  editing--;
}

for (const id of ['settings', 'copying', 'away']) {
  $(id).addEventListener('change', save);
  $(id).addEventListener('submit', e => e.preventDefault());
}
$('report').addEventListener('click', async () => {
  const open = $('report-box').hidden;
  if (open) {
    const reply = await fetch('/api/report', { headers: { Authorization: `Bearer ${key}` } }).catch(() => null);
    $('report-text').textContent = reply?.ok ? await reply.text() : 'The report could not be made. Open Hesper again on this PC.';
    $('copied').textContent = '';
  }
  $('report-box').hidden = !open;
  $('report').textContent = open ? 'Hide the report' : 'Show a report';
  $('report').setAttribute('aria-expanded', open);
});
$('copy').addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText($('report-text').textContent);
    $('copied').textContent = 'Copied.';
  } catch {
    getSelection().selectAllChildren($('report-text'));
    $('copied').textContent = 'Press Ctrl+C to copy.';
  }
});
$('clear').addEventListener('click', async () => {
  if (!confirm('Clear the session history? This cannot be undone.')) return;
  await ask('/api/sessions', 'DELETE').catch(() => {});
  look();
});

async function look() {
  try {
    const before = saves;
    const state = await ask('/api/state');
    show(state, before === saves);
  } catch (e) {
    drawFlow(null);
    $('figures').hidden = true;
    setText('there', '');
    setText('headline', e.status === 401 ? 'Open Hesper again' : 'Hesper is not running');
    setText('explain', e.status === 401 ? 'This page is from an earlier start. Open Hesper on this PC to get a new one.' : 'Start Hesper on this PC. This page will continue by itself.');
  }
}

(async () => {
  await look();
  for (;;) {
    if (!document.hidden) await look();
    await new Promise(r => setTimeout(r, 500));
  }
})();
