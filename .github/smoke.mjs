// Starts the built program, opens its page and simulates the default character of every class once: does it run on this system at all?
import { execFileSync, spawn } from 'node:child_process'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import vm from 'node:vm'

const port = 7399, url = `http://localhost:${port}`
const exe = join('target', 'release', process.platform == 'win32' ? 'feralsim.exe' : 'feralsim')
// its own empty data folder, and no update of the game data: the numbers must be those of the commit
const env = { ...process.env, FERALSIM_DIR: mkdtempSync(join(tmpdir(), 'feralsim-')), FERALSIM_WOWSIMS: 'http://127.0.0.1:9/' }
const app = spawn(exe, ['serve', '--port', port, '--no-open'], { env, stdio: 'inherit' })
const need = (ok, what) => { if (!ok) throw Error(what); console.log('ok:', what) }
const json = async (path, body) => (await fetch(`${url}/api/${path}`, body && { method: 'POST', body: JSON.stringify(body) })).json()
try {
  let info
  for (let i = 0; i < 100 && !info; i++) try { info = await json('info') } catch { await new Promise(r => setTimeout(r, 100)) }
  need(info?.setup, 'the program answers')
  const page = await (await fetch(url)).text()
  new vm.Script(page.slice(page.indexOf("<script>\n'use strict'") + 8, page.lastIndexOf('</script>')))
  need(page.includes('feralsim'), 'the page is served and its script can be read')
  need((await fetch(`${url}/scene.js`)).ok, 'the 3D code is served')
  for (const who of ['rogue', 'paladin']) need((await fetch(`${url}/${who}`)).ok, `the page of the ${who} is served`)
  for (const [i, who] of ['druid', 'rogue', 'paladin'].entries()) {
    const path = i ? who + '/' : '', args = i ? [who] : [] // the first class needs no name
    const { setup } = await json(path + 'info'), r = await json(path + 'sim', { setup })
    const want = JSON.parse(execFileSync(exe, [...args, 'json'], { env, input: JSON.stringify({ n: 20000, setup }) + '\n' })).lanes
    need(want > 300 && Math.abs(r.dps / want - 1) < 0.003, `the default ${who} does ${r.dps?.toFixed(1)} DPS on the page and ${want?.toFixed(1)} on the command line`)
  }
} catch (e) { console.error('failed:', e.message); process.exitCode = 1 } finally { app.kill() }
