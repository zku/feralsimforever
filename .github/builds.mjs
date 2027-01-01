// Are the talent presets still the best build for each way to play? For every preset with a way to play: the best gear for
// it, without limit and up to item level 66, then the best build in both, among all builds that have the talents that make it
// what it is. Prints them beside the presets, and fails if a preset is more than 3 DPS behind in both.
// node .github/builds.mjs http://localhost:7391/ [class ...]   with a running program; some minutes per class
const [, , url = 'http://localhost:7391/', ...classes] = process.argv
/// [talent tree, talent, least, most]
const DAGGERS = [[0, 16, 1, 1]] // the search gives Mutilate two daggers, which Backstab needs one of
const WAYS = {
  druid: { 'Cat (Shred)': [[1, 6, 3, 3]], 'Cat (Claw)': [[1, 6, 0, 0]] },
  rogue: { 'Combat, Sinister Strike': [[1, 18, 1, 1]], 'Combat, Backstab': [[1, 15, 1, 1], [1, 3, 3, 3], [2, 2, 1, 5], [0, 16, 0, 0], [0, 13, 0, 0], [2, 17, 0, 0]], 'Combat, Venom': [[0, 13, 1, 1], [1, 15, 1, 1]], Mutilate: [[0, 16, 1, 1]], 'Hemorrhage, Seal Fate': [[2, 15, 1, 1], [2, 17, 0, 0]], 'Death Mark': [[2, 17, 1, 1]] },
  paladin: { 'Unsealed Wrath': [[2, 16, 1, 1]], 'Holy Shock': [[0, 13, 1, 1]] }
}
let behind = 0
for (const who of classes.length ? classes : Object.keys(WAYS)) {
  const api = async (path, body = {}) => { const r = await fetch(`${url}api/${who}/${path}`, { method: 'POST', body: JSON.stringify(body) }), j = await r.json(); if (!r.ok) throw Error(j.error); return j }
  const search = async q => { const { id } = await api('bulk', q); for (;;) { const v = await api(`bulk/${id}`); if (v.error) throw Error(v.error); if (v.done) return v; await new Promise(r => setTimeout(r, 300)) } }
  const info = await api('info'), none = info.setup.gear.map(() => []), slots = [...none.keys()], apls = info.rotations.filter(r => r.name != 'Simple').map(r => r.text)
  for (const [name, talents] of Object.entries(WAYS[who])) {
    const preset = info.talents.find(t => t.name == name).talents, must = talents => ({ talents, items: [], enchants: [], stats: [] }), free = { slots: none, talents: [], apls, free_talents: true }
    const found = new Set([preset]), gears = []
    for (const max_ilvl of [999, 66]) gears.push((await search({ setup: { ...info.setup, talents: preset }, mode: 'best', pool: { phase: 1, enchants: true, max_ilvl }, space: free, fights: 8192, must: must(/Backstab/.test(name) ? DAGGERS : talents) })).rows[0].gear)
    for (const gear of gears) for (const r of (await search({ setup: { ...info.setup, talents: preset, gear }, mode: 'best', pool: { fixed: slots, phase: 1, enchants: false }, space: free, fights: 32768, must: must(talents) })).rows.slice(0, 8)) if (r.vs_top > -1.5) found.add(r.talents)
    const dps = []
    for (const gear of gears) { const o = {}; for (const r of (await search({ setup: { ...info.setup, gear }, mode: 'all', space: { slots: none, talents: [...found], apls }, fights: 65536 })).rows) o[r.talents] = Math.max(o[r.talents] || 0, r.dps); dps.push(o) }
    const list = [...found].sort((a, b) => dps[0][b] - dps[0][a]), gap = Math.min(...list.map(t => Math.min(...dps.map(o => o[preset] - o[t])))), lost = list.some(t => dps.every(o => o[t] > o[preset] + 3))
    behind += lost
    console.log(`${who}, ${name}${lost ? ': THERE IS A BETTER ONE' : ''}, at most ${(-gap).toFixed(1)} DPS behind`)
    for (const t of list.slice(0, 5).concat(list.indexOf(preset) > 4 ? [preset] : [])) console.log(`  ${t.padEnd(42)} ${dps.map(o => o[t]?.toFixed(1)).join('  ')}${t == preset ? '  the preset' : ''}`)
  }
}
process.exit(behind ? 1 : 0)
