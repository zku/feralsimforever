// node web/build.mjs <feralsim_web.wasm> <folder>: puts the web page together, ready to be served from any folder.
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
const [wasm, to] = process.argv.slice(2), here = new URL('.', import.meta.url), file = p => new URL(p, here)
const parts = { 'feralsim.wasm': wasm, 'web.js': file('site/web.js'), 'worker.js': file('site/worker.js'), 'scene.js': file('../ui/scene.js') }
const page = readFileSync(file('../ui/index.html'), 'utf8')
// one version for all files: a browser never mixes an old one with a new one
const hash = createHash('sha256').update(page)
for (const p of Object.values(parts)) hash.update(readFileSync(p))
const v = '?v=' + hash.digest('hex').slice(0, 12)
mkdirSync(to, { recursive: true })
for (const [n, p] of Object.entries(parts)) copyFileSync(p, `${to}/${n}`)
const at = page.indexOf('<script>')
writeFileSync(`${to}/index.html`, page.slice(0, at) + `<script src="web.js${v}"></script>\n` + page.slice(at))
writeFileSync(`${to}/version.txt`, v)
console.log(`${to}: version ${v}`)
