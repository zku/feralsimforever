// node .github/speed.mjs <old program> <new program> [folder of the old code]: is the new one as fast as the old one?
// Both play the same characters in turns on one core, in short runs, because the machine is shared and its speed changes. Slower
// is only what is slower in two ways: in the middle one of the pairs, each timed back to back, and best run against best run.
// What looks slow is timed again, much longer, before it counts.
import { execFileSync } from 'node:child_process'
import { appendFileSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
const [old, now, code = '.'] = process.argv.slice(2), LIMIT = 0.95, FIGHTS = '16000', dir = mkdtempSync(join(tmpdir(), 'speed-'))
const WHAT = { lanes: 'sixteen fights at once', exact: 'every hit rolled', build: 'preparing a character' }
const jobs = ['druid', 'rogue', 'paladin'].flatMap(c => {
  const data = `${code}/classes/${c}/data`, apl = readFileSync(`${data}/rotations/adaptive.apl`, 'utf8')
  // the default character, and one with random gear
  return JSON.parse(readFileSync(`${data}/reference.json`, 'utf8')).slice(0, 2).map((r, n) => {
    const at = join(dir, `${c}${n}.json`); writeFileSync(at, JSON.stringify({ ...r.setup, apl })); return { c, n, at }
  })
})
const runs = new Map(), run = (exe, ...a) => execFileSync(exe, a, { encoding: 'utf8' })
const keep = (k, who, x) => { if (!runs.has(k)) runs.set(k, [[], []]); runs.get(k)[who].push(x) }
const middle = l => { const s = [...l].sort((a, b) => a - b), m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2 }
const ratio = ([a, b]) => { const top = Math.max(...b) / Math.max(...a), pair = middle(b.map((x, i) => x / a[i])); return Math.abs(top - 1) < Math.abs(pair - 1) ? top : pair }
const num = (t, r) => { const m = r.exec(t); if (!m) throw Error(`cannot read: ${t}`); return +m[1] }
function rounds(n, todo) {
  for (let i = 0; i < n; i++) for (const j of todo) for (const who of i % 2 ? [1, 0] : [0, 1]) {
    const exe = [old, now][who], t = run(exe, j.c, 'bench', FIGHTS, j.at)
    for (const k of ['lanes', 'exact']) keep(`${j.c} ${j.n} ${k}`, who, num(t, new RegExp(`${k}\\s+(\\d+) it/s`)))
    keep(`${j.c} ${j.n} build`, who, 1e6 / num(run(exe, j.c, 'build', j.at), /([\d.]+) us per/))
  }
}
const slow = () => [...runs].filter(([, r]) => ratio(r) < LIMIT).map(([k]) => k)
rounds(12, jobs)
for (let i = 0; i < 2 && slow().length; i++) { console.log('timed again:', slow().join(', ')); rounds(30, jobs.filter(j => slow().some(k => k.startsWith(`${j.c} ${j.n} `)))) }
const bad = slow(), n = x => Math.round(x).toLocaleString('en-US')
const rows = [...runs].map(([k, r]) => { const [c, i, w] = k.split(' '), x = ratio(r); return `| ${c}, ${i == 0 ? 'default' : 'random'} gear | ${WHAT[w]} | ${n(Math.max(...r[0]))} | ${n(Math.max(...r[0]) * x)} | ${x >= 1 ? '+' : '−'}${Math.abs(100 * (x - 1)).toFixed(1)}%${bad.includes(k) ? ' **slower**' : ''} |` })
const gain = [...runs.values()].filter(r => ratio(r) > 1.05).length
const text = ['| | What | Before, per second | Now, per second | |', '|---|---|---|---|---|', ...rows, '',
  bad.length ? `Slower by more than ${Math.round(100 - 100 * LIMIT)}%. Find the time again, or, if it has to be, put the new commit into \`.github/speed-from\` and say why.`
    : gain ? 'As fast as it has to be, and faster in places: with the new commit in `.github/speed-from` it has to stay that fast.' : 'As fast as it has to be.', ''].join('\n')
console.log(text)
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `## Speed\n\n${text}\n`)
process.exit(bad.length ? 1 : 0)
