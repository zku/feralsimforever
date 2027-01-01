// node web/build.mjs <folder with the wasm files> <folder>: puts the web page together, ready to be served from any folder. The files are
// <class>.wasm and <class>-relaxed.wasm, the same with the instructions of newer browsers (relaxed SIMD). The first class has the page itself; every other one lies in a folder with its name and uses the same files.
import { createHash } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
const classes = ['druid', 'rogue', 'paladin'], [from, to] = process.argv.slice(2), file = p => new URL(p, import.meta.url)
const parts = { 'web.js': file('site/web.js'), 'worker.js': file('site/worker.js'), 'scene.js': file('../ui/scene.js') }
for (const c of classes) for (const n of [`${c}.wasm`, `${c}-relaxed.wasm`]) parts[n] = `${from}/${n}`
const page = readFileSync(file('../ui/index.html'), 'utf8').replace('/* classes */', () => classes.map(c => readFileSync(file(`../classes/${c}/page.js`), 'utf8')).join(''))
// one version for all files: a browser never mixes an old one with a new one
const hash = createHash('sha256').update(page)
for (const p of Object.values(parts)) hash.update(readFileSync(p))
const v = '?v=' + hash.digest('hex').slice(0, 12)
mkdirSync(to, { recursive: true })
for (const [n, p] of Object.entries(parts)) copyFileSync(p, `${to}/${n}`)
const at = page.indexOf("<script>\n'use strict'")
if (at < 0) throw Error('the script of the page was not found')
classes.forEach((c, i) => {
  const folder = i ? c + '/' : '', up = i ? '../' : ''
  mkdirSync(`${to}/${folder}`, { recursive: true })
  writeFileSync(`${to}/${folder}index.html`, page.slice(0, at) + `<script src="${up}web.js${v}" data-of="${c}"></script>\n` + page.slice(at))
})
writeFileSync(`${to}/version.txt`, v)
// the addon, as the folder that goes into Interface/AddOns
execFileSync('zip', ['-q', '-r', '-X', '-FS', resolve(to, 'FeralSim.zip'), 'FeralSim'], { cwd: file('../addon') })
console.log(`${to}: version ${v}`)
