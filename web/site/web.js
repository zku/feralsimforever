// Stands in for the program behind the page: the simulator runs in this browser, one copy per core. Pages like this one
// may not share memory between cores (that takes headers GitHub does not send), so work travels as messages.
{
  const me = new URL(document.currentScript.src), v = me.search // the version, so that all files belong together
  // the page of another class lies in a folder of its own and says which simulator it uses
  const base = new URL('.', me).href
  // newer browsers have faster instructions for the same sums; this asks for one of them
  const relaxed = WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 25, 1, 23, 0, 253, 12, ...Array(16).fill(0), 253, 129, 2, 11]))
  const wasm = document.currentScript.dataset.of + (relaxed ? '-relaxed.wasm' : '.wasm')
  const cores = Math.max(1, Math.min(16, navigator.hardwareConcurrency || 4))
  // requests worth splitting, the most urgent first; a newer one replaces an older one of its kind
  const RANK = { sim: 0, rank: 1, versus: 2, points: 3, weights: 3, mistakes: 3, variants: 4 }, SEARCH = 5
  let lead, crew = [], queue = [], next = 1, module

  class Copy {
    constructor() { this.open = new Map(); this.begin() }
    begin() {
      this.w = new Worker(base + 'worker.js' + v)
      this.w.onmessage = ({ data: m }) => {
        if (m.piece) return add({ rank: SEARCH, job: { do: 'piece', what: m.what }, end: n => lead.ask({ do: 'answer', of: m.piece, numbers: n }), fail: e => console.error(e) })
        const o = this.open.get(m.id); this.open.delete(m.id)
        if (m.error !== undefined) o.no(Error(m.error)); else { if (m.live) o.live?.(m.live); o.yes(m.ok) }
        if (m.broken) { this.w.terminate(); for (const o of this.open.values()) o.no(Error(m.error)); this.open.clear(); if (this == lead) queue = queue.filter(q => q.rank != SEARCH); this.begin() }
      }
      this.ready = this.ask({ do: 'start', module })
    }
    ask(m, live) { return new Promise((yes, no) => { m.id = next++; this.open.set(m.id, { yes, no, live }); this.w.postMessage(m) }) }
  }
  const add = q => { queue.push(q); give() }
  function give() {
    for (const c of crew) {
      if (c.busy || !queue.length) continue
      let k = 0; for (let i = 1; i < queue.length; i++) if (queue[i].rank < queue[k].rank) k = i
      const q = queue.splice(k, 1)[0]; c.busy = true
      c.ready.then(() => c.ask(q.job, q.live)).then(q.end, q.fail).finally(() => { c.busy = false; give() })
    }
  }
  const start = (async () => {
    const r = await fetch(base + wasm + v); if (!r.ok) throw Error('The simulator could not be loaded.')
    const code = await r.arrayBuffer()
    try { module = await WebAssembly.compile(code) } catch { throw Error('This browser cannot run the simulator. Current versions of Chrome, Edge, Firefox and Safari can.') }
    lead = new Copy(); await lead.ready
    crew = Array.from({ length: cores }, () => new Copy())
  })()
  const running = {}
  // work that somebody watches (`show`), as far as it is, put together from the shares that are done
  const lives = {}
  function add_up(live, l) {
    if (l.cells) { live.fights = l.fights; live.about = l.about; l.cells.forEach((x, i) => { if (x !== null || !(i in live.cells)) live.cells[i] = x }); return }
    l.bins.forEach((n, i) => live.bins[i] += n)
    for (const k of ['done', 'n', 'sum', 'squares']) live[k] += l[k]
  }
  let info
  function split(path, body, b) {
    running[path]?.(Error('superseded'))
    if (path == 'sim' && !b.show) for (const p of ['variants', 'weights', 'mistakes']) running[p]?.(Error('superseded')) // another character
    // a long simulation gives way to everything else, and comes in small shares, so that there is something to see
    const long = path == 'sim' && !!b.show, of = Math.max(cores * 3, !b.show ? 0 : long ? Math.ceil(b.fights / 8000) : 100), shares = [], from = performance.now()
    const live = !b.show ? null : !long ? { id: b.show, cells: [] } : { of: b.fights * 1.33, done: 0, n: 0, sum: 0, squares: 0, bins: Array(80).fill(0) }
    if (live) lives[path] = live
    return new Promise((yes, no) => {
      let left = of, open = true
      const stop = e => { open = false; queue = queue.filter(q => q.stop != stop); if (running[path] == stop) delete running[path]; no(e) }
      running[path] = stop
      for (let me = 0; me < of; me++) queue.push({
        rank: long ? RANK.variants + .5 : RANK[path], stop, job: { do: 'share', path, body, me, of, live: live && (long ? '""' : path) }, live: l => open && add_up(live, l), fail: e => open && stop(e),
        end: s => { shares[me] = s; if (--left || !open) return; if (running[path] == stop) delete running[path]; lead.ask({ do: 'merge', path, body, shares }).then(t => { const r = JSON.parse(t); if (path == 'sim') { const s = (performance.now() - from) / 1e3; r.speed = 2 * r.fights / s; r.exact.seconds = s } yes(r) }, no) },
      })
      give()
    })
  }
  window.feralWeb = {
    version: v, base,
    async api(path, b) {
      await start
      const body = b === undefined ? '' : JSON.stringify(b)
      if (path in RANK) return split(path, body, b)
      if (path == 'pulse') return lives[b ?? 'sim'] ?? {}
      if (path == 'data') {
        // `made` is what this page works with, or something else once a newer version of the page is online
        info ??= await window.feralWeb.api('info')
        const now = await fetch(base + 'version.txt', { cache: 'no-store' }).then(r => r.ok ? r.text() : '', () => '')
        return { made: now && now.trim() != v ? -1 : info.made, job: {}, log: [] }
      }
      if (/^data(\/|$)/.test(path)) throw Error('This needs the version that runs on your computer.')
      if (path == 'bulk') queue = queue.filter(q => q.rank != SEARCH) // the search before it is over
      const r = JSON.parse(await lead.ask({ do: 'call', path, body }))
      return path == 'info' ? { ...r, cores } : r
    },
  }
}
