// node .github/speed-web.mjs <folder with the old wasm files> <folder with the new ones>: is the new version for browsers as fast as
// the old one? Both play the same characters in turns in one process, and several processes do that, because a browser's compiler
// settles differently every time. What counts is the middle one of their ratios; what looks slow is timed again before it counts.
import { execFileSync } from 'node:child_process'
import { appendFileSync, readFileSync } from 'node:fs'
import { cpus } from 'node:os'
import { fileURLToPath } from 'node:url'
const LIMIT = 0.95, GROUPS = 30, middle = l => [...l].sort((a, b) => a - b)[l.length >> 1]
function load(path) {
  const enc = new TextEncoder(), dec = new TextDecoder()
  const compile = (at, len) => { const t = X.__indirect_function_table, k = t.grow(1); t.set(k, new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array(X.memory.buffer, at, len).slice()), { e: { m: X.memory } }).exports.f); return k }
  const X = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(path)), { host: { clock: () => performance.now(), post() {}, compile } }).exports
  X.start()
  const put = t => { const b = enc.encode(t), at = X.room(b.length); new Uint8Array(X.memory.buffer, at, b.length).set(b); return b.length }
  return (path, body) => { const p = put(path), c = X.call(p, put(JSON.stringify(body) ?? '')), o = dec.decode(new Uint8Array(X.memory.buffer, X.out_at(), X.out_len())); if (c) throw Error(o); return JSON.parse(o) }
}
const [, me, old, now, who] = process.argv
if (who) {
  const M = [old, now].map(f => load(`${f}/${who}-relaxed.wasm`)), { setup: S, rotations } = M[0]('info')
  const tuned = rotations.find(r => /tuned/i.test(r.name)) ?? rotations[0], bare = { ...S, gear: S.gear.map((g, k) => k > 9 && k < 14 ? { id: 0, ench: 0, sfx: 0 } : g) }
  const out = [['default character', S], ['tuned rotation', { ...S, apl: tuned.text }], ['no rings or trinkets', bare]].map(([name, setup]) => {
    const q = { setup, slot: 0, options: [S.gear[0]], groups: GROUPS }, t = [[], []]
    for (let i = 0; i < 4; i++) for (const m of M) m('rank', q)
    for (let i = 0; i < 9; i++) for (const k of i % 2 ? [1, 0] : [0, 1]) { const s = performance.now(); M[k]('rank', q); t[k].push(GROUPS * 32e3 / (performance.now() - s)) }
    return { name, was: Math.max(...t[0]), ratio: middle(t[1].map((x, i) => x / t[0][i])) }
  })
  console.log(JSON.stringify(out))
} else {
  const all = new Map(), time = (c, n) => { for (let i = 0; i < n; i++) for (const r of JSON.parse(execFileSync(process.execPath, [fileURLToPath(import.meta.url), old, now, c], { encoding: 'utf8' }))) { const k = `${c}, ${r.name}`; all.set(k, [...all.get(k) ?? [], r]) } }
  const of = k => middle(all.get(k).map(r => r.ratio)), slow = () => [...all.keys()].filter(k => of(k) < LIMIT)
  const classes = ['druid', 'rogue', 'paladin']
  for (const c of classes) time(c, 7)
  if (slow().length) { console.log('timed again:', slow().join('; ')); for (const c of classes) if (slow().some(k => k.startsWith(c))) time(c, 20) }
  const bad = slow(), n = x => Math.round(x).toLocaleString('en-US')
  const text = ['| | Before, fights per second | Now | |', '|---|---|---|---|', ...[...all.keys()].map(k => { const was = Math.max(...all.get(k).map(r => r.was)), x = of(k); return `| ${k} | ${n(was)} | ${n(was * x)} | ${x >= 1 ? '+' : '−'}${Math.abs(100 * (x - 1)).toFixed(1)}%${bad.includes(k) ? ' **slower**' : ''} |` }), '', `${cpus()[0].model}, V8 ${process.versions.v8}`, ''].join('\n')
  console.log(text)
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `## Speed in browsers, one core\n\n${text}\n`)
  process.exit(bad.length ? 1 : 0)
}
