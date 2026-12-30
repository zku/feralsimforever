// node web/build.mjs <feralsim_web.wasm> <the same for the rogue> <folder>: puts the web page together, ready to be served
// from any folder. The rogue's page lies in the folder rogue inside it and uses the same files.
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
const [wasm, rogue, to] = process.argv.slice(2), here = new URL('.', import.meta.url), file = p => new URL(p, here)
const parts = { 'feralsim.wasm': wasm, 'rogue.wasm': rogue, 'web.js': file('site/web.js'), 'worker.js': file('site/worker.js'), 'scene.js': file('../ui/scene.js') }
const page = readFileSync(file('../ui/index.html'), 'utf8')
// one version for all files: a browser never mixes an old one with a new one
const hash = createHash('sha256').update(page)
for (const p of Object.values(parts)) hash.update(readFileSync(p))
const v = '?v=' + hash.digest('hex').slice(0, 12)
mkdirSync(`${to}/rogue`, { recursive: true })
for (const [n, p] of Object.entries(parts)) copyFileSync(p, `${to}/${n}`)
const at = page.indexOf("<script>\n'use strict'")
if (at < 0) throw Error('the script of the page was not found')
const put = (name, from, module) => writeFileSync(`${to}/${name}`, page.slice(0, at) + `<script src="${from}web.js${v}" data-wasm="${module}"></script>\n` + page.slice(at))
put('index.html', '', 'feralsim.wasm')
put('rogue/index.html', '../', 'rogue.wasm')
writeFileSync(`${to}/version.txt`, v)
console.log(`${to}: version ${v}`)
