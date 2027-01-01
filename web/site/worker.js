// One copy of the simulator. The page starts one per core, and one more that leads: it answers small requests, puts the
// shares of big ones together and runs searches, whose pieces it hands out through the page.
let X
const enc = new TextEncoder(), dec = new TextDecoder()
// making room can replace the memory's buffer, so that comes first
const put = b => { const n = b.byteLength, at = X.room(n); new Uint8Array(X.memory.buffer, at, n).set(new Uint8Array(b.buffer ?? b, b.byteOffset ?? 0, n)); return n }
const out = () => new Uint8Array(X.memory.buffer, X.out_at(), X.out_len()).slice()
const done = code => { const o = out(); if (code) throw Error(dec.decode(o)); return o }
// A rotation as code of its own (shared/jit.rs): says where in the simulator's table of functions it is. 0: it does without.
const compile = (at, len) => {
  try {
    const code = new WebAssembly.Module(new Uint8Array(X.memory.buffer, at, len).slice()), t = X.__indirect_function_table
    const k = t.grow(1); t.set(k, new WebAssembly.Instance(code, { e: { m: X.memory } }).exports.f); return k
  } catch { return 0 }
}
const jobs = {
  async start({ module }) {
    const post = (at, len, id) => postMessage({ piece: id, what: dec.decode(new Uint8Array(X.memory.buffer, at, len)) })
    X = (await WebAssembly.instantiate(module, { host: { clock: () => performance.now(), post, compile } })).exports
    X.start()
  },
  call: m => dec.decode(done(X.call(put(enc.encode(m.path)), put(enc.encode(m.body))))),
  share: m => done(X.share(put(enc.encode(m.path)), put(enc.encode(m.body)), m.me, m.of)),
  merge(m) { const p = put(enc.encode(m.path)), b = put(enc.encode(m.body)); m.shares.forEach(put); return dec.decode(done(X.merge(p, b))) },
  piece: m => done(X.piece(put(enc.encode(m.what)))),
  answer(m) { put(m.numbers); X.answer(m.of) },
}
onmessage = async ({ data: m }) => {
  let r
  // with a share of work that somebody watches goes what its fights looked like
  try { r = { id: m.id, ok: await jobs[m.do](m) }; if (m.live) r.live = JSON.parse(jobs.call({ path: 'pulse', body: m.live })) } catch (e) {
    // a panic leaves its reason behind; after one this copy cannot be trusted any more
    const broken = e instanceof WebAssembly.RuntimeError
    r = { id: m.id, error: broken ? dec.decode(out()) || e.message : e.message, broken }
  }
  postMessage(r, r.ok instanceof Uint8Array ? [r.ok.buffer] : [])
}
