// node .github/open.mjs <address> | <folder>: opens the page in Chrome, as somebody would, and uses it. Needs playwright-core.
import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join } from 'node:path'
import { chromium } from 'playwright-core'

let at = process.argv[2], server
if (!at.startsWith('http')) { // in a subfolder, as on GitHub
  const type = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.txt': 'text/plain' }, dir = at
  server = createServer(async (q, r) => {
    const p = new URL(q.url, 'http://x').pathname.replace(/^\/sub\//, '').replace(/^$/, 'index.html')
    try { const b = await readFile(join(dir, p)); r.writeHead(200, { 'content-type': type[extname(p)] ?? 'application/octet-stream' }).end(b) } catch { r.writeHead(404).end() }
  }).listen(7398)
  at = 'http://localhost:7398/sub/'
}
const browser = await chromium.launch({ channel: 'chrome' }), page = await browser.newPage(), wrong = []
page.on('pageerror', e => wrong.push(e.message))
const need = (ok, what) => { if (!ok) throw Error(what); console.log('ok:', what) }
const dps = async () => { await page.waitForFunction('simmed==JSON.stringify(S.setup)', null, { timeout: 60000 }); return parseFloat(await page.innerText('.dps')) }
try {
  await page.route('**/wow.zamimg.com/**', r => r.abort())
  await page.goto(at)
  await page.waitForSelector('.dps', { timeout: 60000 }).catch(async () => { throw Error('no result: ' + await page.innerText('#tab')) })
  const first = await dps()
  need(first > 300, `the page opens and simulates: ${first} DPS`)
  await page.evaluate('S.setup.buffs.kings=false;changed()')
  const less = await dps()
  need(less < first - 5, `without Blessing of Kings: ${less} DPS`)
  for (const t of await page.locator('#nav button').allInnerTexts()) { await page.click(`#nav button:has-text("${t}")`); await page.waitForTimeout(1500); need((await page.innerText('#tab')).length > 100 && !wrong.length, `tab ${t}${wrong.length ? ': ' + wrong[0] : ''}`) }
  await page.evaluate("S.think=false;U.tab='Find the best';draw();run({...bulkReq(),mode:'all',space:{slots:S.setup.gear.map((g,k)=>k?[]:[g,{...g,ench:0}]),talents:[],apls:allRots()},fights:2048},'bulk')")
  await page.waitForFunction('J&&J.v&&J.v.done', null, { timeout: 120000 })
  need(await page.evaluate('!J.v.error&&J.v.rows.length>1&&J.v.rows[0].dps>300'), 'a search ends with a ranking')
  await page.evaluate("Object.assign(S.bulk,{lock:LAB.map((_,k)=>k).filter(k=>k!=9),free:false,allrot:false});bulkTab()")
  await page.click('[data-quick="1"]'); await page.click('#run')
  await page.waitForFunction('J?.v?.done', null, { timeout: 120000 })
  need(await page.evaluate('!J.v.error&&J.v.rows.length>1&&J.v.rows.every(r=>r.gear[9].ench==8737)'), 'a search keeps its rules')
  await page.evaluate('simulate(2e5,rain(2e5))')
  need(await page.evaluate('last.fights==2e5&&Math.abs(last.dps/last.exact.dps-1)<.002'), 'a long simulation ends')
  for (const [b, rows, what] of [['weights', '.climb.over [role=row]', 'stat weights'], ['worth', '.pot~table tr', 'buff values'], ['slips', '.slips.over [role=cell]', 'what mistakes cost']]) {
    await page.click(`[data-a=${b}]`)
    await page.waitForFunction(q => document.querySelectorAll(q).length > 9, rows, { timeout: 60000 })
    need(!await page.evaluate("$('#dlg').open"), `${what} end with a list`)
  }
  await page.evaluate("$('#reset').click();$('#rsy').click()")
  const mine = await page.evaluate("S.setup.gear.map(g=>g.id?{id:g.id,enchant:g.ench}:null)"), was = await page.evaluate('S.setup.talents')
  mine[16] = { id: 263411 }; mine[1] = { id: 999999 }
  await page.click('#io'); await page.fill('#iot', JSON.stringify({ class: 'druid', flavor: 'forever', gear: { items: mine }, race: 'NightElf', talents: '050021-55' }))
  await page.click('[data-all=""]')
  need((await page.innerText('.gone')).includes('999999'), 'the import names an item that it does not know')
  await page.click('#ioi'); await page.waitForFunction("!$('#dlg').open")
  need(await page.evaluate(t => S.setup.talents == t && S.setup.gear[16].id == 263411 && !S.setup.gear[1].id && S.setup.gear[2].ench > 0, was), 'importing only items leaves the talents alone')
  await page.click('#io'); await page.click('#iou')
  need(await page.evaluate('S.setup.gear[1].id>0'), 'an import can be undone')
  need(!wrong.length, 'no errors on the page')
} catch (e) { console.error('failed:', e.message, ...wrong); process.exitCode = 1 } finally { await browser.close(); server?.close() }
