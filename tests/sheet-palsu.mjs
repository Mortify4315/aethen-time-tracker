// Code.gs asli dengan sheet palsu di memori, termasuk redirect 302 seperti Google. Tidak ada panggilan nyata.
// node tests/sheet-palsu.mjs → POST /exec; GET /log melihat isinya; GET /mati dan /hidup meniru gangguan.
import http from 'node:http';
import vm from 'node:vm';
import { readFileSync } from 'node:fs';
import { randomUUID } from 'node:crypto';
const KODE = 'a'.repeat(32), H = 3600e3, now = Date.now();
const tab = {
  People: [['Name'], ['Ani'], ['Budi']], 'Task Types': [['Task'], ['Audio QC'], ['Meetings'], ['Tech & Tools'], ['Talent Recruitment'], ['Other']],
  Log: [['ID', 'Person', 'Task', 'Other', 'Note', 'Start', 'End', 'Source'], ['T20261221-090000-111111', 'Ani', 'Tech & Tools', '', 'form vendor', new Date(now - 3 * H), new Date(now - 2 * H), 'Timer'], ['T20261221-090000-222222', 'Budi', 'Audio QC', '', 'punya Budi', new Date(now - 3 * H), '', 'Timer']],
};
const sheet = (n) => ({
  getMaxRows: () => tab[n].length + 5, insertRowAfter() {},
  getRange(r, c, h = 1, w = 1) {
    if (typeof r === 'string') return { getValues: () => tab[n].slice(1).map((x) => [x[0]]) };
    const o = { setNumberFormat: () => o, getValues: () => Array.from({ length: h }, (_, i) => Array.from({ length: w }, (_, j) => tab[n][r - 1 + i]?.[c - 1 + j] ?? '')),
      setValues(v) { v.forEach((b, i) => b.forEach((x, j) => { (tab[n][r - 1 + i] ??= Array(8).fill(''))[c - 1 + j] = typeof x === 'string' ? x.replace(/^'/, '') : x; })); return o; }, setValue: (x) => o.setValues([[x]]) };
    return o;
  },
});
const ctx = vm.createContext({ Date, Logger: console, Utilities: {}, LockService: { getScriptLock: () => ({ waitLock() {}, releaseLock() {} }) }, PropertiesService: { getScriptProperties: () => ({ getProperty: (k) => (k === 'key_' + KODE ? 'Ani' : null) }) },
  SpreadsheetApp: { openById: () => ({ getSheetByName: sheet }), flush() {} }, ContentService: { MimeType: {}, createTextOutput: (t) => ({ setMimeType: () => t }) } });
vm.runInContext(readFileSync(new URL('../../time-tracker-extension/apps-script/Code.gs', import.meta.url), 'utf8'), ctx);
let mati = false; const hasil = new Map();
http.createServer(async (q, s) => {
  if (q.url === '/log') return s.end(JSON.stringify(tab.Log));
  if (q.url === '/mati' || q.url === '/hidup') { mati = q.url === '/mati'; return s.end('ok'); }
  if (mati) return s.writeHead(500, { 'Content-Type': 'text/html' }).end('<html>error');
  if (q.method === 'GET') return s.end(hasil.get(q.url) ?? '404');
  let b = ''; for await (const c of q) b += c;
  const u = '/echo/' + randomUUID(); hasil.set(u, ctx.doPost({ postData: { contents: b } }));
  s.writeHead(302, { Location: u }).end();
}).listen(process.env.PORT || 8793, '127.0.0.1');
