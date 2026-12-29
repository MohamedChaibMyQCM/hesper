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

function setText(id, english) {
  const text = t(english);
  if ($(id).textContent !== text) $(id).textContent = text;
}

function figure(id, value, unit, bad) {
  const dd = $(id);
  dd.textContent = value;
  const small = document.createElement('small');
  small.textContent = ` ${t(unit)}`;
  dd.append(small);
  dd.classList.toggle('bad', !!bad);
}

// What joins the two sides is the last two minutes of the stream: its
// thickness is the quality that was used. Newest at your device.
function drawFlow(stream) {
  if (stream?.state !== 'streaming') return $('flow').setAttribute('d', '');
  const heights = stream.points.map(p => p.target_kbps);
  heights.push(stream.live.target_kbps);
  if (heights.length === 1) heights.push(heights[0]);
  const top = Math.max(...heights, 1);
  const step = 1000 / (heights.length - 1);
  const half = heights.map(h => 2 + 15 * Math.sqrt(h / top));
  const point = (h, i, sign) => `${(i * step).toFixed(1)} ${(50 + sign * h).toFixed(1)}`;
  const upper = half.map((h, i) => point(h, i, -1));
  const lower = half.map((h, i) => point(h, i, 1)).reverse();
  $('flow').setAttribute('d', `M${upper.join('L')}L${lower.join('L')}Z`);
}

/** off, ready, reach, direct or relay: the same five as in the apps. */
function linkState(state, stream) {
  if (stream) return stream.state !== 'streaming' ? 'reach' : stream.path === 'relay' ? 'relay' : 'direct';
  return state.engine || state.pc?.engine === 'running' ? 'ready' : 'off';
}

function showLink(now, title) {
  $('link').dataset.state = $('mini').dataset.state = now;
  setText('mini-said', title);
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
  return ['Ready', 'Open Hesper on your phone or laptop and choose this PC.'];
}

function deviceName(state, stream) {
  if (!stream) return '';
  const who = state.events.find(e => e.kind === 'stream-began')?.who || t('Your device');
  return stream.path === 'relay' && stream.relay ? `${who}, through ${stream.relay.toUpperCase()}` : who;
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
    what.textContent = t(a.what);
    action.textContent = t(a.action);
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
  label.append(t(name), input);
  return [label, input];
}

function button(text, attributes) {
  return Object.assign(document.createElement('button'), { type: 'button', textContent: t(text) }, attributes);
}

function waitingDevice(device) {
  const form = document.createElement('form');
  form.className = 'device';
  form.dataset.id = device.id;
  const from = document.createElement('small');
  from.textContent = t(device.address ? `From ${device.address}` : 'From an unknown address');
  const [numberLabel, number] = field('Number on the device', { className: 'number', inputMode: 'numeric', autocomplete: 'off', maxLength: 4, pattern: '[0-9]{4}', required: true });
  const [nameLabel, name] = field('Name', { value: device.name || t('My device'), maxLength: 40, autocomplete: 'off', required: true });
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
    name.textContent = device.name || t('Unnamed device');
    const remove = button('Remove');
    remove.setAttribute('aria-label', t(`Remove ${name.textContent}`));
    remove.addEventListener('click', () => {
      if (confirm(t(`Remove ${name.textContent}? If it is connected now, it is cut off. It needs a new number to come back.`))) answerDevice({ do: 'forget', id: device.id });
    });
    li.append(name, remove);
    return li;
  }));
}

async function aboutFiles(body) {
  try {
    await ask('/api/files', 'POST', body);
    setText('saved-sharing', '');
  } catch (e) {
    $('saved-sharing').className = 'bad';
    setText('saved-sharing', e.message);
  }
  look();
}

// Rebuild a list only when it changed, so a button keeps the focus.
function list(id, items, make) {
  const text = JSON.stringify(items);
  if ($(id).dataset.now === text) return;
  $(id).dataset.now = text;
  $(id).replaceChildren(...items.map(make));
}

function showFiles(files) {
  if (!files) return;
  $('files-box').hidden = !files.address;
  if (files.problem) {
    $('saved-sharing').className = 'bad';
    setText('saved-sharing', files.problem);
    $('saved-sharing').dataset.problem = 1;
  } else if ($('saved-sharing').dataset.problem) {
    delete $('saved-sharing').dataset.problem;
    setText('saved-sharing', '');
  }
  if (!files.address) return;
  setText('folder', files.folder);
  const { invitation } = files;
  $('invitation').hidden = !invitation;
  $('invite').hidden = !!invitation;
  if (invitation) {
    setText('invitation-address', files.address);
    setText('invitation-code', invitation.code.replace(/(....)/, '$1 '));
    setText('invitation-time', `Works once, for ${Math.ceil(invitation.seconds / 60)} more min.`);
    const { qr } = invitation;
    if (qr && $('qr').dataset.now !== invitation.code) {
      $('qr').dataset.now = invitation.code;
      $('qr').setAttribute('viewBox', `-4 -4 ${qr.width + 8} ${qr.width + 8}`);
      const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
      path.setAttribute('d', qr.path);
      $('qr').replaceChildren(path);
    }
  }
  list('arriving', files.arriving, f => {
    const li = document.createElement('li');
    li.textContent = t(`${f.name} from ${f.from}, ${Math.floor(f.received / f.size * 100)}%`);
    return li;
  });
  list('file-devices', files.devices, device => {
    const li = document.createElement('li');
    const words = document.createElement('div');
    const added = document.createElement('small');
    added.textContent = t(`Connected ${new Date(device.added * 1000).toLocaleDateString(LOCALE, { day: 'numeric', month: 'short', year: 'numeric' })}`);
    words.append(device.name, added);
    const remove = button('Remove');
    remove.setAttribute('aria-label', t(`Remove ${device.name} from file sharing`));
    remove.addEventListener('click', () => {
      if (confirm(t(`Remove ${device.name}? It can't use the folder any more, and needs a new code to come back.`))) aboutFiles({ do: 'remove', id: device.id });
    });
    li.append(words, remove);
    return li;
  });
}

const length = s => (s < 60 ? `${s} s` : s < 3600 ? `${Math.round(s / 60)} min` : `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`);

function showSessions(list) {
  $('sessions-table').hidden = $('clear').hidden = !list.length;
  $('no-sessions').hidden = !!list.length;
  $('sessions').replaceChildren(...list.map(s => {
    const tr = document.createElement('tr');
    const when = new Date(s.started * 1000).toLocaleString(LOCALE, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
    for (const text of [when, length(s.seconds), PATH[s.path][1], `${mbps(s.average_kbps)} Mbps`, `${percent(s.loss)}%`, `${s.average_rtt_ms} ms`]) {
      tr.insertCell().textContent = t(text);
    }
    return tr;
  }));
}

let streaming = false;

function showUpdate({ update, version, streams }) {
  if (!update) return;
  streaming = !!streams.length;
  const { cannot, doing, newest, looked, problem, previous } = update;
  const DOING = {
    looking: 'Looking for a new version.',
    downloading: 'Downloading and checking the new version.',
    asking: 'Windows asks for your permission now.',
    installing: 'Installing. Hesper stops for a moment and then opens again.',
  };
  setText('update-said', cannot ?? DOING[doing] ?? problem ?? (newest ? `Hesper ${newest} is ready. You have ${version}.` : looked ? `Hesper ${version} is the newest version.` : `You have Hesper ${version}.`));
  $('update-said').classList.toggle('bad', !doing && !cannot && !!problem);
  $('update-buttons').hidden = $('updating').hidden = !!cannot;
  $('update-install').hidden = !newest;
  $('update-back').hidden = !previous;
  setText('update-install', newest ? `Install ${newest}` : '');
  setText('update-back', !previous ? '' : previous.localeCompare(version, 'en', { numeric: true }) > 0 ? `Return to ${previous}` : `Go back to ${previous}`);
  for (const id of ['update-look', 'update-install', 'update-back']) $(id).disabled = !!doing;
}

async function aboutUpdate(what) {
  if (what !== 'look' && !confirm($(`update-${what}`).textContent + t('? Windows will ask for permission.') + (streaming ? t(' The stream stops for about a minute.') : ''))) return;
  await ask('/api/update', 'POST', { do: what }).catch(() => {});
  look();
}

const EVENTS = {
  started: () => 'Hesper started',
  restarted: () => 'Windows started',
  slept: e => `This PC woke up after ${length(+e.what)} of sleep`,
  asked: e => `${e.who} asked to connect`,
  paired: e => `${e.who} was accepted as a new device`,
  'wrong-number': e => `Wrong number for ${e.who}`,
  refused: e => `${e.who} was refused`,
  removed: e => `${e.who} was removed`,
  'stream-began': e => `${e.who} started a stream`,
  'stream-ended': e => `The stream to ${e.who} ended after ${length(+e.what)}`,
  'wrong-code': e => `${e.who} typed a wrong code for shared files`,
  'files-joined': e => `${e.who} can now use the shared folder`,
  'files-removed': e => `${e.who} can no longer use the shared folder`,
  'file-received': e => `${e.who} sent ${e.what}`,
  'file-taken': e => `${e.who} got ${e.what}`,
  'app-allowed': e => `Devices may now start ${e.what}`,
  'app-removed': e => `Devices can no longer start ${e.what}`,
  setting: e => ({ 'files-on': 'File sharing was switched on', 'files-off': 'File sharing was switched off', 'clipboard-on': 'Clipboard sharing was switched on', 'clipboard-off': 'Clipboard sharing was switched off' }[e.what]),
  updated: e => `Hesper is now version ${e.what}`,
  cleared: () => 'This list was cleared',
};
const SERIOUS = ['paired', 'wrong-number', 'wrong-code'];
let allEvents = false;

function showEvents(events) {
  $('clear-events').hidden = !events.length;
  $('more-events').hidden = allEvents || events.length <= 6;
  list('events', allEvents ? events : events.slice(0, 6), e => {
    const li = document.createElement('li');
    const what = document.createElement('span');
    const when = document.createElement('small');
    what.textContent = t(EVENTS[e.kind]?.({ ...e, who: e.who || t('A device') }) ?? e.kind);
    what.classList.toggle('serious', SERIOUS.includes(e.kind));
    when.textContent = new Date(e.at * 1000).toLocaleString(LOCALE, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
    li.append(what, when);
    return li;
  });
}

function showPc(state) {
  if (!state.pc) return;
  const { pc, network } = state;
  const facts = [
    ['Processor', pc.processor],
    ['Memory', `${pc.memory_gb} GB`],
    ['Graphics', pc.graphics.map(g => g.encodes.length ? `${g.name} (${g.encodes.join(', ')})` : g.name).join(t(' and '))],
    ['Screen', pc.screens.map(s => `${s.width} x ${s.height}, ${s.hz} Hz${s.is_virtual ? t(' (virtual)') : ''}`).join(t(' and ')) || 'None'],
    ['Private network', { ready: `On, ${network.address}`, 'signed-out': 'Signed out', off: 'Off', 'not-installed': 'Not installed' }[network.status] || 'Not known'],
    ['Engine', state.engine ? `Hesper ${state.engine}` : 'Not the Hesper version'],
    ['Hesper', state.version],
  ];
  const text = JSON.stringify(facts);
  if ($('pc').dataset.now === text) return;
  $('pc').dataset.now = text;
  $('pc').replaceChildren(...facts.flatMap(([name, value]) => {
    const dt = document.createElement('dt');
    const dd = document.createElement('dd');
    dt.textContent = t(name);
    dd.textContent = t(value);
    dd.dir = 'auto';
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
  $('when').value = s.awake_hours ? 'hours' : '';
  $('from').value = clock(s.awake_from);
  $('to').value = clock(s.awake_to);
  showHours();
  $('clipboard').checked = s.share_clipboard;
  $('files').checked = s.share_files;
  $('daily').checked = s.look_for_updates;
  let option = [...$('limit').options].find(o => +o.value === s.limit_kbps);
  if (!option) {
    option = new Option(`${mbps(s.limit_kbps)} Mbps`, s.limit_kbps);
    $('limit').add(option);
  }
  $('limit').value = option.value;
  explainLimit();
}

// Between minutes since midnight and what a time field uses.
const clock = m => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
const minutes = text => { const [h, m] = text.split(':'); return h * 60 + +m; };

function showHours() {
  $('hours').hidden = !$('awake').checked;
  $('times').hidden = !$('when').value;
}

let programs = null;
let allowed = [];

function showApps({ list: apps, busy, problem }) {
  $('apps-section').hidden = !apps;
  $('no-apps').hidden = !!apps;
  if (!apps) return;
  const changed = JSON.stringify(apps) !== JSON.stringify(allowed);
  allowed = apps;
  list('apps', apps, app => {
    const li = document.createElement('li');
    const name = document.createElement('span');
    name.textContent = app.desktop ? t(app.name) : app.name;
    name.dir = 'auto';
    li.append(name);
    if (!app.desktop) {
      const remove = button('Remove');
      remove.setAttribute('aria-label', t(`Remove ${app.name}`));
      remove.addEventListener('click', () => aboutApp({ do: 'remove', name: app.name }));
      li.append(remove);
    }
    return li;
  });
  if (changed) showPrograms();
  for (const b of document.querySelectorAll('#apps button, #programs button')) b.disabled = busy;
  if (problem) setText('apps-said', problem);
}

function showPrograms() {
  if (!programs) return;
  const words = $('find-app').value.toLowerCase().split(/\s+/).filter(Boolean);
  const taken = new Set(allowed.map(a => a.name.toLowerCase()));
  const found = programs.filter(p => !taken.has(p.name.toLowerCase()) && words.every(w => p.name.toLowerCase().includes(w)));
  list('programs', found.slice(0, 6), program => {
    const li = document.createElement('li');
    const name = document.createElement('span');
    name.textContent = program.name;
    name.dir = 'auto';
    // A shortcut can have any name, so show what it really starts.
    const path = document.createElement('small');
    path.textContent = program.path;
    path.dir = 'ltr';
    const words = document.createElement('div');
    words.append(name, path);
    const add = button('Allow');
    add.setAttribute('aria-label', t(`Allow ${program.name}`));
    add.addEventListener('click', () => aboutApp({ do: 'allow', path: program.path }));
    li.append(words, add);
    return li;
  });
  setText('programs-said', found.length > 6 ? `${found.length - 6} more. Type part of the name.` : found.length ? '' : 'Nothing found. Hesper looks in the Start menu and on the desktop. Apps from the Microsoft Store are not included.');
}

async function aboutApp(body) {
  setText('apps-said', '');
  try {
    await ask('/api/apps', 'POST', body);
  } catch (e) {
    setText('apps-said', e.message);
  }
  look();
}

$('find-app').addEventListener('input', showPrograms);
$('add-app').addEventListener('click', async () => {
  const open = $('add-app-box').hidden;
  $('add-app-box').hidden = !open;
  $('add-app').setAttribute('aria-expanded', open);
  setText('add-app', open ? 'Close' : 'Add an app');
  if (!open) return;
  $('find-app').focus();
  setText('programs-said', 'Looking for programs.');
  try {
    programs = await ask('/api/programs');
    showPrograms();
  } catch (e) {
    setText('programs-said', e.message);
  }
});

let screensShown = '';

function showScreens({ streams, screens, pc }) {
  $('screens-section').hidden = !streams.length || screens.names.length < 2;
  const labels = screens.names.map((name, i) => {
    const known = pc?.screens.find(s => s.name === name);
    return `${known?.is_virtual ? 'Virtual screen' : `Screen ${i + 1}`}${known ? `, ${known.width} x ${known.height}` : ''}`;
  });
  const text = JSON.stringify([screens, labels]);
  if (text === screensShown) return;
  screensShown = text;
  const focused = document.activeElement?.dataset?.screen;
  $('screens').replaceChildren(...screens.names.map((name, i) => {
    const button = document.createElement('button');
    button.type = 'button';
    button.textContent = t(labels[i]);
    button.dataset.screen = name;
    button.setAttribute('aria-pressed', i === screens.now);
    button.addEventListener('click', () => chooseScreen(name));
    return button;
  }));
  if (focused) [...$('screens').children].find(b => b.dataset.screen === focused)?.focus();
}

async function chooseScreen(name) {
  try {
    await ask('/api/screen', 'POST', { name });
    setText('screens-said', '');
  } catch (e) {
    setText('screens-said', e.message);
  }
  look();
}

let switching = false;

function showPower(power) {
  if (!power) return;
  const next = power.next_wake && new Date(power.next_wake * 1000).toLocaleString(LOCALE, { weekday: 'long', hour: '2-digit', minute: '2-digit' });
  setText('next-wake', next ? `At other times it sleeps when Windows wants. If it is asleep then, it wakes itself on ${next}. It can't switch itself on after a shutdown.` : '');
  $('restart').hidden = power.before_sign_in == null;
  if (!switching) $('before-sign-in').checked = !!power.before_sign_in;
  const by = [power.cable && 'cable', power.wifi && 'Wi-Fi'].filter(Boolean).map(t).join(t(' or '));
  setText('wake-help', by ? `Asleep, and you're at home? Open this PC's menu in the Hesper app on another device, and wake it there. Windows allows this PC to be woken by ${by}. From away, only something that is awake at home can wake it.` : "Windows doesn't let any network card wake this PC from sleep.");
}

async function switchRestart() {
  switching = true;
  const said = $('saved-restart');
  try {
    await ask('/api/power', 'POST', { before_sign_in: $('before-sign-in').checked });
    said.className = '';
    said.textContent = t('Saved.');
  } catch (e) {
    said.className = 'bad';
    said.textContent = t(e.message);
  }
  switching = false;
  look();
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
  document.title = stream ? `${t(title)} · Hesper` : 'Hesper';
  drawFlow(stream);
  showLink(linkState(state, stream), title);
  $('figures').hidden = !stream;
  if (stream) {
    const l = stream.live;
    figure('f-rate', mbps(l.target_kbps), 'Mbps');
    figure('f-loss', percent(l.loss), '%', l.loss > 0.05);
    figure('f-delay', l.rtt_ms || '…', 'ms', l.rtt_ms > 120);
    figure('f-fps', Math.round(l.fps), 'fps');
  }
  showAdvice([...(stream?.advice ?? []), ...state.advice]);
  showScreens(state);
  showApps(state.apps);
  showDevices(state.devices);
  if (upToDate) showSettings(state.settings);
  showFiles(state.files);
  showSessions(state.sessions);
  showEvents(state.events);
  showPc(state);
  showPower(state.power);
  showUpdate(state);
}

async function save(event) {
  editing++;
  saves++;
  explainLimit();
  showHours();
  const said = $({ away: 'saved-away', copying: 'saved-copying', sharing: 'saved-sharing', updating: 'saved-updating' }[event.currentTarget.id] ?? 'saved');
  try {
    if (!$('from').value || !$('to').value) throw new Error('Choose both times.');
    await ask('/api/settings', 'PUT', { adaptive: $('adaptive').checked, adapt_frames: $('frames').checked, limit_kbps: +$('limit').value, keep_awake: $('awake').checked, awake_hours: !!$('when').value, awake_from: minutes($('from').value), awake_to: minutes($('to').value), share_clipboard: $('clipboard').checked, share_files: $('files').checked, look_for_updates: $('daily').checked });
    said.className = '';
    said.textContent = t('Saved.');
  } catch (e) {
    said.className = 'bad';
    said.textContent = t(e.message);
  }
  editing--;
}

for (const id of ['settings', 'copying', 'sharing', 'away', 'updating']) {
  $(id).addEventListener('change', save);
  $(id).addEventListener('submit', e => e.preventDefault());
}
$('restart').addEventListener('change', switchRestart);
$('restart').addEventListener('submit', e => e.preventDefault());
$('invite').addEventListener('click', () => aboutFiles({ do: 'invite' }));
$('close-invitation').addEventListener('click', () => aboutFiles({ do: 'close' }));
$('show-folder').addEventListener('click', () => aboutFiles({ do: 'show' }));
$('report').addEventListener('click', async () => {
  const open = $('report-box').hidden;
  if (open) {
    const reply = await fetch('/api/report', { headers: { Authorization: `Bearer ${key}` } }).catch(() => null);
    $('report-text').textContent = reply?.ok ? await reply.text() : t('The report could not be made. Open Hesper again on this PC.');
    $('copied').textContent = '';
  }
  $('report-box').hidden = !open;
  setText('report', open ? 'Hide the report' : 'Show a report');
  $('report').setAttribute('aria-expanded', open);
});
$('copy').addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText($('report-text').textContent);
    setText('copied', 'Copied.');
  } catch {
    getSelection().selectAllChildren($('report-text'));
    setText('copied', 'Press Ctrl+C to copy.');
  }
});
$('clear').addEventListener('click', async () => {
  if (!confirm(t('Clear the session history? This cannot be undone.'))) return;
  await ask('/api/sessions', 'DELETE').catch(() => {});
  look();
});

for (const what of ['look', 'install', 'back']) $(`update-${what}`).addEventListener('click', () => aboutUpdate(what));
$('more-events').addEventListener('click', () => {
  allEvents = true;
  look();
});
$('clear-events').addEventListener('click', async () => {
  if (!confirm(t('Clear this list? This cannot be undone.'))) return;
  await ask('/api/events', 'DELETE').catch(() => {});
  look();
});

// One place at a time. The choice stays when the page is loaded again.
function go(view) {
  if (!$(`view-${view}`)) view = 'now';
  for (const v of document.querySelectorAll('.view')) v.hidden = v.id !== `view-${view}`;
  for (const b of document.querySelectorAll('nav button')) {
    if (b.dataset.view === view) b.setAttribute('aria-current', 'page');
    else b.removeAttribute('aria-current');
  }
  sessionStorage.setItem('hesper-view', view);
}
for (const b of document.querySelectorAll('nav button')) {
  b.addEventListener('click', () => {
    go(b.dataset.view);
    scrollTo(0, 0);
  });
}
go(sessionStorage.getItem('hesper-view') ?? 'now');

async function look() {
  try {
    const before = saves;
    const state = await ask('/api/state');
    show(state, before === saves);
  } catch (e) {
    drawFlow(null);
    showLink('off', e.status === 401 ? 'Open Hesper again' : 'Not running');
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
