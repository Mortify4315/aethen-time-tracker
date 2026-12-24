const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const SHIFT = 9 * 3600000; // panjang pita: 9 jam sejak mulai, lalu ikut memanjang
let S = null, pilih = false, gantiKode = false;
const M = { task: '', mundur: 0 }; // isian "Tambah manual"

const p2 = (n) => String(n).padStart(2, '0');
const hm = (t) => { const d = new Date(t); return `${p2(d.getHours())}:${p2(d.getMinutes())}`; };
const dur = (ms) => { const m = Math.floor(ms / 60000); return m < 60 ? `${m} mnt` : `${Math.floor(m / 60)} j ${p2(m % 60)} mnt`; };
const label = (e) => (e.taskType === 'Other' && e.other ? e.other : e.taskType);
const el = (tag, props, ...isi) => { const e = Object.assign(document.createElement(tag), props); e.append(...isi); return e; };
const fail = (msg) => { $('error').textContent = msg || ''; $('error').hidden = !msg; };
/** true = berhasil. */
const send = (cmd, arg) => core.invoke(cmd, arg).then(() => { fail(); return true; }, (e) => { fail(String(e)); return false; });
/** "9", "9:05", "9.05", "0905" jadi menit; null kalau bukan jam. */
function menit(s) {
  const m = s.trim().match(/^(\d{1,2})(?:[:.]?(\d{2}))?$/);
  return m && +m[1] < 24 && +(m[2] || 0) < 60 ? +m[1] * 60 + +(m[2] || 0) : null;
}
const pada = (mundur, mnt) => { const d = new Date(); d.setHours(0, mnt, 0, 0); d.setDate(d.getDate() - mundur); return d.getTime(); };

// Jendela tertutup begitu user klik ke luar, jadi isian yang belum disimpan diingat.
const DRAF = ['lainIsi', 'mOther', 'mMulai', 'mSelesai', 'mNote'];
const simpanDraf = () => localStorage.setItem('draf', JSON.stringify({ M, isi: DRAF.map((id) => $(id).value), buka: ['lain', 'rinci', 'manual'].filter((id) => !$(id).hidden) }));
const buka = (id, tombol, on = $(id).hidden) => { $(id).hidden = !on; if (tombol) $(tombol).setAttribute('aria-expanded', on); };

// Tema jambu biji (menu klik kanan ikon). 12 biji = 60 menit. Gayanya di jambu.css.
const DAUN = '<path class="kulit" d="M75 13c1-9 9-13 20-11-2 9-10 13-20 11Z"/><path class="tangkai" d="M75 17v-7"/>';
$('iris').innerHTML = `${DAUN}<circle class="kulit" cx="75" cy="78" r="65"/><circle class="rim" cx="75" cy="78" r="60"/><circle class="daging" cx="75" cy="78" r="56.5"/>${Array.from({ length: 12 }, (_, i) => `<ellipse class="biji" cx="75" cy="27.5" rx="3.1" ry="4.7" transform="rotate(${i * 30 + 15} 75 78)"/>`).join('')}`;
$('utuh').innerHTML = `${DAUN}<circle class="kulit" cx="75" cy="78" r="60"/><path class="kilap" d="M38 62c5-13 15-21 27-24"/><g class="muka"><circle cx="58" cy="84" r="4.6"/><circle cx="92" cy="84" r="4.6"/></g><path class="senyum" d="M67 93c4 6 12 6 16 0"/><g class="pipi"><circle cx="46" cy="94" r="6"/><circle cx="104" cy="94" r="6"/></g>`;

function tick() {
  if (!S?.connected) return;
  const now = Date.now(), day = new Date(now).setHours(0, 0, 0, 0), cur = S.running || S.paused;
  if (cur) {
    const s = Math.max(0, Math.floor((cur.doneMs + (S.running ? now - cur.start : 0)) / 1000));
    $('jam').textContent = `${Math.floor(s / 3600)}:${p2(Math.floor(s / 60) % 60)}`;
    $('detik').textContent = p2(s % 60);
    if (S.jambu) $('iris').querySelectorAll('.biji').forEach((b, i) => { const n = Math.floor(s / 300) % 12; b.classList.toggle('isi', i < n || (i === n && !!S.running)); b.classList.toggle('kini', i === n && !!S.running); });
  }
  // Yang lewat tengah malam dihitung sejak 00:00. Baris tanpa jam selesai cuma dihitung kalau itu timer yang jalan.
  const rows = S.log.filter((e) => (e.end ?? now) > day && (e.end || e.id === S.running?.id)).map((e) => ({ ...e, a: Math.max(e.start, day), b: Math.max(e.end ?? now, e.start) })).sort((x, y) => x.a - y.a);
  const from = rows[0]?.a ?? now, span = Math.max(SHIFT, now - from);
  $('pita').replaceChildren(...rows.map((e) => {
    const i = el('i', { className: e.id === S.running?.id ? 'kini' : '' });
    i.style.left = `${(e.a - from) / span * 100}%`; i.style.width = `calc(${(e.b - e.a) / span * 100}% - ${e.end ? 2 : 0}px)`;
    return i;
  }));
  $('mulai').textContent = rows.length ? `Mulai ${hm(from)}` : 'Belum ada jam hari ini';
  $('total').textContent = rows.length ? dur(rows.reduce((a, e) => a + e.b - e.a, 0)) : '';
  if ($('rinci').hidden) return;
  const sig = JSON.stringify([rows.map((e) => [e.id, e.taskType, e.other, e.note, e.end]), Math.floor(now / 60000)]);
  if ($('list').dataset.sig === sig) return;
  $('list').dataset.sig = sig;
  $('list').replaceChildren(...rows.reverse().map((e) => el('li', { title: `${label(e)}${e.note ? `, ${e.note}` : ''} (${dur(e.b - e.a)})` }, el('span', {}, `${hm(e.start)}–${e.end ? hm(e.end) : 'kini'}`), el('b', {}, label(e) + (e.note ? `, ${e.note}` : '')))));
}

const mulai = (task, other = '') => { pilih = false; return send('start', { task, other }).then((ok) => { if (ok) { $('lain').hidden = true; $('lainIsi').value = ''; simpanDraf(); $('note').focus(); } }); };
function chips(id, isi, dipilih, klik) {
  $(id).replaceChildren(...isi.map((t) => { const b = el('button', { type: 'button', onclick: () => klik(t) }, String(t)); b.setAttribute('aria-pressed', t === dipilih); return b; }));
}

/** Waktu nggak aktif yang ditampilkan: yang sedang dijeda dulu (tanpa `to`), lalu yang sudah lewat. */
const jeda = () => (S.away && S.paused ? { from: S.away.from } : S.skipped[0] && { from: S.skipped[0].start, to: S.skipped[0].end });

function render(s) {
  if (s) S = s;
  if (!S) return;
  const cur = S.running || S.paused, masuk = !S.connected || gantiKode, g = jeda(), pakaiNama = S.people.length > 0;
  document.body.classList.toggle('jambu', S.jambu);
  document.body.dataset.tema = S.theme;
  $('sapa').hidden = masuk || !!cur;
  $('siapa').hidden = !masuk || !pakaiNama;
  $('masuk').hidden = !masuk || pakaiNama;
  $('keluar').textContent = pakaiNama ? 'Not you?' : 'Ganti kode';
  $('bawah').hidden = masuk;
  $('timer').hidden = masuk || !cur;
  $('daftar').hidden = masuk;
  $('gap').hidden = masuk || !g;
  if (masuk) {
    if (pakaiNama) chips('orangPilih', S.people, S.connected ? S.person : null, pilihOrang);
    return void ($('lain').hidden = true);
  }
  if (!cur) pilih = false;

  if (g) {
    $('gapJudul').textContent = g.to ? `Nggak aktif ${hm(g.from)} sampai ${hm(g.to)} (${dur(g.to - g.from)}), nggak dihitung.` : `Dijeda sejak ${hm(g.from)}, nggak ada gerakan.`;
    $('gapOke').hidden = !g.to; // selagi dijeda, lanjutnya lewat tombol play
  }
  if (cur) {
    $('timer').classList.toggle('diam', !S.running);
    $('task').textContent = label(cur);
    $('ganti').setAttribute('aria-expanded', pilih);
    $('toggle').title = S.running ? 'Jeda' : 'Lanjut';
    $('toggle').setAttribute('aria-label', $('toggle').title);
    $('ikJeda').toggleAttribute('hidden', !S.running); $('ikLanjut').toggleAttribute('hidden', !!S.running);
    $('note').disabled = !S.running;
    $('note').hidden = !S.running && !cur.note;
    if (document.activeElement !== $('note')) $('note').value = cur.note;
  }

  // Belum mulai: kerjaan terakhir paling atas, tinggal satu klik.
  const akhir = cur ? null : [...S.log].sort((a, b) => b.start - a.start).find((e) => S.tasks.includes(e.taskType));
  const nama = cur && !pilih ? [] : S.tasks.filter((t) => t === 'Other' || (t !== akhir?.taskType && t !== cur?.taskType));
  $('daftar').replaceChildren(...nama.map((t) => el('button', { onclick: () => { if (t !== 'Other') return mulai(t); $('lain').hidden = false; $('lainIsi').focus(); simpanDraf(); } }, t)));
  if (akhir) {
    const ik = $('ikLanjut').cloneNode(true); ik.removeAttribute('hidden'); ik.removeAttribute('id');
    $('daftar').prepend(el('button', { className: 'akhir', onclick: () => mulai(akhir.taskType, akhir.other) }, el('span', {}, label(akhir)), ik));
  }
  if (cur && !pilih) $('lain').hidden = true;

  $('sync').hidden = !S.sync.error;
  $('sync').textContent = S.sync.error ? `${S.pending ? `${S.pending} catatan belum terkirim. ` : ''}${S.sync.error}` : '';
  $('ditolak').hidden = !S.rejected.length;
  $('ditolakIsi').textContent = S.rejected.length ? `Ditolak sheet: ${S.rejected.map((r) => `${label(r)} ${hm(r.start)} (${r.error})`).join(', ')}` : '';

  $('lupa').hidden = !S.running;
  if (!S.running) buka('telat', 'lupa', false);
  chips('idle', [10, 15, 30, 60], S.idleMin, (min) => send('idle_min', { min }));
  chips('auto', ['Ya', 'Tidak'], S.autostart ? 'Ya' : 'Tidak', (v) => send('autostart', { on: v === 'Ya' }));
  chips('tema', ['Grafit', 'Hijau', 'Putih'], S.jambu ? '' : S.theme[0].toUpperCase() + S.theme.slice(1), (t) => send('theme', { name: t.toLowerCase() }));
  $('orang').textContent = S.person;
  formManual();
  tick();
}

function formManual() {
  chips('mTask', S.tasks, M.task, (t) => { M.task = t; formManual(); simpanDraf(); });
  $('mOther').hidden = M.task !== 'Other';
  $('mTgl').textContent = M.mundur === 0 ? 'Hari ini' : M.mundur === 1 ? 'Kemarin' : new Date(pada(M.mundur, 0)).toLocaleDateString('id-ID', { weekday: 'short', day: 'numeric', month: 'short' });
  $('maju').disabled = M.mundur === 0;
  const r = rentang();
  $('mSimpan').textContent = r ? `Simpan ${dur(r.end - r.start)}` : 'Simpan';
}
function rentang() {
  const a = menit($('mMulai').value), b = menit($('mSelesai').value);
  if (a === null || b === null || a === b) return null;
  return { start: pada(M.mundur, a), end: pada(b < a ? M.mundur - 1 : M.mundur, b) }; // selesai lebih kecil = lewat tengah malam
}

$('masuk').onsubmit = async (e) => {
  e.preventDefault(); $('sambung').disabled = true; $('sambung').textContent = 'Menyambungkan';
  const ok = await send('connect', { key: $('kode').value });
  $('sambung').disabled = false; $('sambung').textContent = 'Sambungkan';
  if (ok) { gantiKode = false; $('kode').value = ''; render(); }
};
async function pilihOrang(nama) {
  const semua = [...$('orangPilih').children];
  semua.forEach((b) => { b.disabled = true; });
  const ok = await send('choose', { name: nama });
  semua.forEach((b) => { b.disabled = false; });
  if (ok) { gantiKode = false; render(); }
}
$('keluar').onclick = () => { gantiKode = true; render(); if (!S.people.length) $('kode').focus(); };
$('toggle').onclick = () => send('toggle');
$('stop').onclick = () => send('stop', { at: null });
$('ganti').onclick = () => { pilih = !pilih; render(); };
$('hari').onclick = () => { buka('rinci', 'hari'); $('list').dataset.sig = ''; tick(); simpanDraf(); };
$('sync').onclick = () => core.invoke('opened');
$('buang').onclick = () => send('drop_rejected');
$('gapHitung').onclick = () => send('skip', { from: jeda().from, count: true });
$('gapOke').onclick = () => send('skip', { from: jeda().from, count: false });
$('note').oninput = () => S.running && send('note', { id: S.running.id, text: $('note').value });
$('note').onkeydown = (e) => { if (e.key === 'Enter') $('note').blur(); };
$('lain').onsubmit = (e) => { e.preventDefault(); mulai('Other', $('lainIsi').value.trim()); };
$('lupa').onclick = () => { buka('telat', 'lupa'); $('telatJam').focus(); };
$('telat').onsubmit = async (e) => {
  e.preventDefault();
  const m = menit($('telatJam').value);
  if (m === null) return fail('Tulis jamnya seperti 14:30');
  const at = pada(0, m) > Date.now() ? pada(1, m) : pada(0, m); // jam yang terakhir lewat
  if (await send('stop', { at })) { $('telatJam').value = ''; buka('telat', 'lupa', false); }
};
$('tambah').onclick = () => { buka('manual', 'tambah'); simpanDraf(); };
$('mundur').onclick = () => { M.mundur++; formManual(); simpanDraf(); };
$('maju').onclick = () => { M.mundur = Math.max(0, M.mundur - 1); formManual(); simpanDraf(); };
$('manual').oninput = formManual;
$('manual').onsubmit = async (e) => {
  e.preventDefault();
  const r = rentang();
  if (!M.task) return fail('Pilih task dulu');
  if (!r) return fail('Tulis jamnya seperti 09:00 dan 10:30');
  if (!(await send('manual', { entry: { taskType: M.task, other: $('mOther').value, note: $('mNote').value, ...r } }))) return;
  Object.assign(M, { task: '', mundur: 0 }); $('manual').reset(); buka('manual', 'tambah', false); simpanDraf(); render();
};
addEventListener('input', simpanDraf);
addEventListener('keydown', (e) => { if (e.key === 'Escape') core.invoke('hide'); });
addEventListener('contextmenu', (e) => e.preventDefault());

event.listen('state', (e) => render(e.payload)).then(() => core.invoke('view')).then((s) => {
  try {
    const d = JSON.parse(localStorage.getItem('draf'));
    if (d) { Object.assign(M, d.M); DRAF.forEach((id, i) => { $(id).value = d.isi[i] || ''; }); }
    if (d?.buka.includes('manual') && (d.M.task || d.isi.some(Boolean))) { buka('rinci', 'hari', true); buka('manual', 'tambah', true); }
    if ($('lainIsi').value && d.buka.includes('lain')) { $('lain').hidden = false; pilih = !!(s.running || s.paused); }
  } catch { /* draf rusak: abaikan */ }
  render(s);
  // Tinggi jendela ikut isi, termasuk ruang bayangan; lebih tinggi dari layar berarti di-scroll.
  document.querySelector('main').style.maxHeight = `${Math.max(320, screen.availHeight - 90)}px`;
  const fit = () => core.invoke('ready', { height: document.body.offsetHeight });
  fit(); new ResizeObserver(fit).observe(document.body);
  if (s.connected) core.invoke('opened');
});
setInterval(tick, 1000);
