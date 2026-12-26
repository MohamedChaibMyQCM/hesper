'use strict';
const $ = id => document.getElementById(id);
const PIECE = 8 * 1024 * 1024;

async function ask(path, method = 'GET', body) {
  const reply = await fetch(path, { method, headers: { 'X-Hesper': '1' }, body: body && JSON.stringify(body) });
  const data = await reply.json();
  if (!reply.ok) throw Object.assign(new Error(data.error), { status: reply.status });
  return data;
}

const size = b => {
  for (const [unit, step] of [['GB', 1e9], ['MB', 1e6], ['KB', 1e3]]) {
    if (b >= step) return t(`${(b / step).toFixed(b < step * 10 ? 1 : 0)} ${unit}`);
  }
  return t(b === 1 ? '1 byte' : `${b} bytes`);
};

function say(text, bad) {
  $('said').textContent = t(text);
  $('said').classList.toggle('bad', !!bad);
}

function button(text, action) {
  const b = Object.assign(document.createElement('button'), { type: 'button', textContent: t(text) });
  b.addEventListener('click', action);
  return b;
}

// Joining. The code can arrive after # in the address, from the picture on the PC.
function showJoin() {
  $('join-section').hidden = false;
  $('send-section').hidden = $('files-section').hidden = $('leave-line').hidden = true;
}

async function join(code) {
  $('join-said').className = '';
  $('join-said').textContent = t('One moment.');
  try {
    await ask('/api/join', 'POST', { code: code.replace(/\D/g, '') });
    $('join-said').textContent = $('code').value = '';
    await look();
  } catch (e) {
    showJoin();
    $('join-said').className = 'bad';
    $('join-said').textContent = t(e.status ? e.message : 'Your PC does not answer.');
  }
}
$('join').addEventListener('submit', e => {
  e.preventDefault();
  join($('code').value);
});

// The list on the PC.
let shown = '';
async function look() {
  try {
    const { files } = await ask('/api/files');
    $('join-section').hidden = true;
    $('send-section').hidden = $('files-section').hidden = $('leave-line').hidden = false;
    if ($('said').dataset.lost) {
      delete $('said').dataset.lost;
      say('');
    }
    $('none').hidden = !!files.length;
    const text = JSON.stringify(files);
    if (text === shown) return;
    shown = text;
    $('files').replaceChildren(...files.map(f => {
      const li = document.createElement('li');
      const name = document.createElement('span');
      const about = document.createElement('small');
      const get = document.createElement('a');
      name.textContent = f.name;
      name.dir = 'auto';
      about.textContent = `${size(f.size)}${arabic ? '،' : ','} ${new Date(f.modified * 1000).toLocaleString(LOCALE, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}`;
      get.href = `/files/${encodeURIComponent(f.name)}`;
      get.download = f.name;
      get.textContent = t('Get');
      get.setAttribute('aria-label', t(`Get ${f.name}`));
      const words = document.createElement('div');
      words.append(name, about);
      li.append(words, get);
      return li;
    }));
  } catch (e) {
    if (e.status === 401) showJoin();
    else {
      $('said').dataset.lost = 1;
      say(e.status ? e.message : 'Your PC does not answer. This page continues when it does.', true);
    }
  }
}

// Sending, one file at a time. A break in the connection only costs time.
const queue = [];
let working = false;

function add(files) {
  for (const file of files) {
    const li = document.createElement('li');
    const words = document.createElement('div');
    const name = document.createElement('span');
    const state = document.createElement('small');
    const bar = Object.assign(document.createElement('progress'), { max: file.size || 1, value: 0 });
    name.textContent = file.name;
    name.dir = 'auto';
    state.textContent = t('Waiting');
    bar.setAttribute('aria-label', t(`Sent of ${file.name}`));
    words.append(name, state);
    const item = { file, li, state, bar, stopped: false };
    item.stop = button('Stop', () => stop(item));
    item.stop.setAttribute('aria-label', t(`Stop sending ${file.name}`));
    li.append(words, item.stop, bar);
    $('sending').append(li);
    queue.push(item);
  }
  work();
}

function stop(item) {
  item.stopped = true;
  item.request?.abort();
  item.wake?.();
  if (item.id) ask(`/api/uploads/${item.id}`, 'DELETE').catch(() => {});
  finish(item, 'Stopped');
}

function finish(item, text, bad) {
  item.state.textContent = t(text);
  item.li.classList.toggle('bad', !!bad);
  item.bar.remove();
  item.stop.remove();
}

function sent(item, bytes) {
  item.bar.value = bytes;
  item.state.textContent = t(`${size(bytes)} of ${size(item.file.size)}`);
}

// XMLHttpRequest, because fetch can't tell how much was sent.
function piece(item, from) {
  return new Promise((done, failed) => {
    const r = item.request = new XMLHttpRequest();
    r.open('PUT', `/api/uploads/${item.id}?at=${from}`);
    r.setRequestHeader('X-Hesper', '1');
    // The PC gives up on a silent connection after 30 seconds, and so do we.
    let watch;
    const alive = () => {
      clearTimeout(watch);
      watch = setTimeout(() => r.abort(), 40000);
    };
    alive();
    r.upload.onprogress = e => {
      alive();
      if (!item.stopped) sent(item, Math.min(from + e.loaded, item.file.size));
    };
    r.onloadend = () => {
      clearTimeout(watch);
      let data = {};
      try { data = JSON.parse(r.responseText); } catch { /* No answer. */ }
      if (r.status === 200) done(data);
      else failed(Object.assign(new Error(data.error), { status: r.status }));
    };
    r.send(item.file.slice(from, from + PIECE));
  });
}

async function send(item) {
  const { file } = item;
  let wait = 1;
  while (!item.stopped) {
    try {
      // Also finds the place where an earlier try stopped.
      let state = await ask('/api/uploads', 'POST', { name: file.name, size: file.size, modified: file.lastModified });
      item.id = state.id;
      if (item.stopped) return void ask(`/api/uploads/${item.id}`, 'DELETE').catch(() => {});
      while (!state.done) {
        sent(item, state.received);
        state = await piece(item, state.received);
        wait = 1;
      }
      return finish(item, state.done === file.name ? `Sent, ${size(file.size)}` : `Sent as ${state.done}`);
    } catch (e) {
      if (item.stopped) return;
      if (e.status === 401) {
        showJoin();
        return finish(item, 'This device is no longer connected.', true);
      }
      // These would fail again. Everything else is worth another try.
      if ([400, 403, 410, 500, 507].includes(e.status)) return finish(item, e.message, true);
      if (!(await readable(file))) return finish(item, 'This file changed or is gone. Choose it again.', true);
      item.state.textContent = t('Waiting for the connection');
      await new Promise(r => {
        item.wake = r;
        setTimeout(r, wait * 1000);
      });
      wait = Math.min(wait * 2, 15);
    }
  }
}

const readable = file => file.slice(0, 1).arrayBuffer().then(() => true, () => false);

async function work() {
  if (working) return;
  working = true;
  for (let item; (item = queue.shift());) {
    if (!item.stopped) await send(item);
    look();
  }
  working = false;
}

$('choose').addEventListener('change', e => {
  add([...e.target.files]);
  e.target.value = '';
});
for (const kind of ['dragover', 'dragleave', 'drop']) {
  addEventListener(kind, e => {
    e.preventDefault();
    $('drop').classList.toggle('over', kind === 'dragover');
    // A folder has no type and can't be read as a file.
    if (kind === 'drop' && !$('send-section').hidden) {
      const files = [...e.dataTransfer.items].filter(i => i.kind === 'file' && !i.webkitGetAsEntry?.()?.isDirectory).map(i => i.getAsFile());
      if (files.length < e.dataTransfer.items.length) say('Folders can\'t be sent. Send the files in them, or a zip.', true);
      add(files);
    }
  });
}
addEventListener('beforeunload', e => {
  if (working) e.preventDefault();
});
$('leave').addEventListener('click', async () => {
  if (!confirm(t('Disconnect this device? It needs a new code to come back.'))) return;
  await ask('/api/leave', 'POST').catch(() => {});
  look();
});

(async () => {
  const code = location.hash.slice(1);
  history.replaceState(null, '', '/');
  await look();
  if (code && !$('join-section').hidden) await join(code);
  for (;;) {
    await new Promise(r => setTimeout(r, 3000));
    if (!document.hidden && $('join-section').hidden) await look();
  }
})();
