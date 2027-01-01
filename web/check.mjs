// node web/check.mjs <folder with the wasm files> <feralsim program> <druid, rogue or paladin>: does the version for browsers give the same
// numbers? Requests are split into shares and put together again, and searches run through their messages, as the page does it.
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
const [from, exe, who] = process.argv.slice(2), [old, module] = ['', '-relaxed'].map(k => new WebAssembly.Module(readFileSync(`${from}/${who}${k}.wasm`))), enc = new TextEncoder(), dec = new TextDecoder()
const pieces = []
let made = 0
// `after`: batches until a rotation becomes code; without it, it never does
function copy(m = module, after = 24) {
  const compile = (at, len) => { const t = X.__indirect_function_table, k = t.grow(1); t.set(k, new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array(X.memory.buffer, at, len).slice()), { e: { m: X.memory } }).exports.f); made++; return k }
  const X = new WebAssembly.Instance(m, { host: { clock: () => performance.now(), post: (at, len, id) => pieces.push([id, dec.decode(new Uint8Array(X.memory.buffer, at, len))]), compile } }).exports
  X.start(); X.jit_after(after ?? 2 ** 32 - 1)
  const put = b => { const n = b.byteLength, at = X.room(n); new Uint8Array(X.memory.buffer, at, n).set(b); return n }
  const done = c => { const o = new Uint8Array(X.memory.buffer, X.out_at(), X.out_len()).slice(); if (c) throw Error(dec.decode(o)); return o }
  const text = (p, b) => [put(enc.encode(p)), put(enc.encode(JSON.stringify(b) ?? ''))]
  return {
    call: (p, b) => JSON.parse(dec.decode(done(X.call(...text(p, b))))),
    share: (p, b, me, of) => done(X.share(...text(p, b), me, of)),
    merge: (p, b, s) => { const t = text(p, b); s.forEach(put); return JSON.parse(dec.decode(done(X.merge(...t)))) },
    piece: t => done(X.piece(put(enc.encode(t)))), answer: (id, n) => { put(n); X.answer(id) },
  }
}
const need = (ok, what) => { if (!ok) { console.error('failed:', what); process.exit(1) } console.log('ok:', what) }
const lead = copy(), crew = copy(), info = lead.call('info'), S = info.setup, near = (a, b, by = 1e-6) => Math.abs(a / b - 1) < by
const split = (p, b, of = 5) => lead.merge(p, b, Array.from({ length: of }, (_, me) => crew.share(p, b, me, of)))
const plain = r => { delete r.speed; delete r.exact?.seconds; return JSON.stringify(r) }
// every rotation with every level of skill, as code and without, with old and with new instructions: to the last bit
const cases = info.rotations.flatMap(r => [{}, ...info.levels].map(l => ({ setup: { ...S, apl: r.text, encounter: { ...S.encounter, ...l, name: undefined } }, slot: 0, options: [{ id: 0, ench: 0, sfx: 0 }], groups: 24 })))
const [first, ...rest] = [[old, null], [old, 0], [module, null], [module, 0]].map(([m, after]) => { const c = copy(m, after); return cases.map(q => JSON.stringify(c.call('rank', q))) })
need(rest.every(r => r.every((x, i) => x == first[i])) && made >= info.rotations.length, `${cases.length} characters, with their rotations as code and without: the same to the last bit`)
for (const [p, b] of [['sim', { setup: S, fights: 3000 }], ['variants', { setup: S, variants: [{ consumes: [13452] }, { consumes: [] }] }], ['versus', { fights: 4000, a: S, b: { ...S, consumes: [13452] } }], ['points', { setup: S }], ['weights', { setup: S }], ['mistakes', { setup: { ...S, encounter: { ...S.encounter, ...info.levels[2], name: undefined } } }], ['rank', { setup: S, slot: 0, options: [S.gear[0], { id: 0, ench: 0, sfx: 0 }] }]])
  need(plain(split(p, b)) == plain(lead.call(p, b)), `${p}: shares put together give the same as one core alone`)
const program = JSON.parse(execFileSync(exe, [who, 'json'], { input: JSON.stringify({ n: 20000, setup: S }) + '\n', env: { ...process.env, FERALSIM_WOWSIMS: 'http://127.0.0.1:9/' } })), here = lead.call('sim', { setup: S })
need(near(here.dps, program.lanes, 2e-3), `the default ${who} does ${here.dps.toFixed(2)} DPS, ${program.lanes.toFixed(2)} in the program`)
const space = { slots: S.gear.map((g, k) => k == 0 ? [g, { ...g, ench: 0 }] : []), talents: info.talents.map(t => t.talents), apls: info.rotations.map(r => r.text), free_talents: true, free_numbers: false }
const { id } = lead.call('bulk', { setup: S, mode: 'best', pool: { fixed: S.gear.map((_, k) => k), enchants: false }, space, fights: 4096 })
let n = 0
for (let p; (p = pieces.shift()); n++) lead.answer(p[0], crew.piece(p[1]))
const v = lead.call('bulk/' + id)
need(v.done && !v.error && v.rows.length > 1 && v.rows[0].vs_base >= 0, `a search in ${n} pieces ends: ${v.rows[0]?.dps.toFixed(1)} DPS, ${v.rows[0]?.vs_base.toFixed(1)} more than the default`)
