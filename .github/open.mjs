// node .github/open.mjs <address> | <folder> [druid, rogue or paladin]: opens the page in Chrome, as somebody would, and uses it. Needs playwright-core.
import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join } from 'node:path'
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { chromium } from 'playwright-core'

let at = process.argv[2], server
const program = at.startsWith('http://localhost')
const who = process.argv[3] ?? 'druid', cat = who == 'druid'
// where the class switch leads, a relic for the import, and talents that are not the default ones
const { tab, relic, race, talents } = { druid: { relic: 263411, race: 'NightElf', talents: '050021-55' }, rogue: { tab: 'Rogue', relic: 278260, race: 'NightElf', talents: '00530320201-32' }, paladin: { tab: 'Paladin', relic: 249442, race: 'Dwarf', talents: '05025-5' } }[who]
if (!at.startsWith('http')) { // in a subfolder, as on GitHub
  const type = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.txt': 'text/plain' }, dir = at
  server = createServer(async (q, r) => {
    const p = new URL(q.url, 'http://x').pathname.replace(/^\/sub\//, '').replace(/^$|\/$/, x => x + 'index.html')
    try { const b = await readFile(join(dir, p)); r.writeHead(200, { 'content-type': type[extname(p)] ?? 'application/octet-stream' }).end(b) } catch { r.writeHead(404).end() }
  }).listen(7398)
  at = 'http://localhost:7398/sub/'
}
const home = at
const browser = await chromium.launch({ channel: 'chrome' }), page = await browser.newPage(), wrong = []
page.on('pageerror', e => wrong.push(e.message))
const need = (ok, what) => { if (!ok) throw Error(what); console.log('ok:', what) }
// a link that opens another tab would put this one in the background, where Chrome hardly draws
page.on('popup', x => wrong.push('a second tab was opened: ' + x.url()))
const dps = async () => { await page.waitForFunction('simmed==JSON.stringify(S.setup)', null, { timeout: 60000 }); return parseFloat(await page.innerText('.dps')) }
try {
  await page.route('**/wow.zamimg.com/**', r => r.abort())
  await page.goto(at)
  if (!cat) { await page.click(`#cls a:has-text("${tab}")`); await page.waitForURL(u => u.pathname.includes('/' + who)) }
  await page.waitForSelector('.dps', { timeout: 60000 }).catch(async () => { throw Error('no result: ' + await page.innerText('#tab')) })
  const first = await dps()
  await page.evaluate('window.seek0=seekSets;seekSets=()=>{}') // the search for the best sets, behind the page, has its own test below and would only slow down the others
  need(first > 300, `the page opens and simulates: ${first} DPS`)
  await page.evaluate('S.setup.buffs.kings=false;changed()')
  const less = await dps()
  need(less < first - 5, `without Blessing of Kings: ${less} DPS`)
  for (const t of await page.locator('#nav button').allInnerTexts()) { await page.click(`#nav button:has-text("${t}")`); await page.waitForTimeout(1500); need((await page.innerText('#tab')).length > 100 && !wrong.length, `tab ${t}${wrong.length ? ': ' + wrong[0] : ''}`) }
  // whom you fight and where: an item that is better against dwarves, by hand and with a boss
  const before = await page.evaluate('JSON.stringify(S.setup)')
  await page.click('#nav button:has-text("Fight and buffs")'); need(await page.locator('[data-boss]').count() == 24, 'every boss can be chosen')
  need(await page.evaluate("RAIDS.slice(0,2).every(([,v])=>v.filter(b=>DB.items.some(i=>waysTo(i).some(w=>w[1]==''+b[0]))).length>=v.length-1)"), 'and the data knows what they drop')
  await page.evaluate("S.setup.gear[12]={id:11815,ench:0,sfx:0};S.setup.gear[13]={id:0,ench:0,sfx:0};changed()"); const plain = await dps()
  await page.selectOption('#mtype', '6'); await page.selectOption('#mkind', { label: 'Dwarf' }); const dwarf = await dps()
  need(dwarf > plain && (await page.innerText('#stronger')).includes('Hand of Justice'), `Hand of Justice is better against a dwarf: ${plain}, ${dwarf}`)
  const docs = await page.evaluate("[$('#guide').href,...$$('#boss a').map(a=>a.href)]")
  need(docs[0].endsWith('docs/guide.md#boss-type-and-biome') && docs[1].endsWith('research/bosses.md'), 'links to the guide and the research')
  // a boss that is changed on this tab changes the ranking on the other one
  const tusk = async () => { await page.click('#nav button:has-text("Gear")'); await page.waitForFunction("rankedFor==JSON.stringify(S.setup)&&D[280573]!==undefined", null, { timeout: 60000 }); return page.evaluate("[D[280573],$('.ranked').textContent].join(' ')") }
  await page.click('#nav button:has-text("Gear")'); await page.click('.slot[data-s="13"] .ic')
  await page.click('#nav button:has-text("Fight and buffs")'); await page.click('[data-boss="3488"]'); await dps(); const demon = await tusk()
  await page.click('#nav button:has-text("Fight and buffs")'); await page.selectOption('#mtype', '0'); await dps(); const other = await tusk()
  need(parseFloat(demon) > parseFloat(other) + 5 && demon.includes('Umbrinoth') && !other.includes('Umbrinoth'), `the Gear tab follows the boss: ${demon} / ${other}`)
  await page.click('#nav button:has-text("Fight and buffs")'); await page.click('#nowhere')
  need(await page.evaluate("JSON.stringify([S.setup.encounter.mob_type,S.setup.encounter.family,S.setup.encounter.areas])") == '[0,0,0]' && await page.$$eval('[data-place]:checked', x => x.length) == 0 && await page.isDisabled('#nowhere'), 'Clear all leaves no type and no biome')
  await page.click('[data-boss="1084"]'); await dps()
  need(await page.evaluate("JSON.stringify([S.setup.encounter.mob_type,S.setup.encounter.family,S.setup.encounter.areas])") == '[3,0,384]' && !(await page.innerText('#stronger')).includes('Hand of Justice'), 'Onyxia is a dragonkin in a volcanic cavern')
  // below the item level of the list, but stronger against this boss: it is there all the same, and so is what is on your list, in both slots
  const medal = async () => page.evaluate("shown.some(i=>i.id==270275)")
  await page.click('#nav button:has-text("Gear")'); await page.click('.slot[data-s="13"] .ic'); need(!(await medal()), 'the list leaves low items out')
  await page.click('#nav button:has-text("Fight and buffs")'); await page.click('[data-boss]:has-text("Bandalar")'); await page.click('#nav button:has-text("Gear")')
  await page.waitForFunction("rankedFor==JSON.stringify(S.setup)&&D[270275]!==undefined", null, { timeout: 60000 }); need(await medal(), 'but not those that are stronger against the boss')
  await page.click('#list [data-c="270275"]'); await page.click('#nav button:has-text("Fight and buffs")'); await page.click('[data-boss="1084"]'); await page.click('#nav button:has-text("Gear")')
  await page.click('.slot[data-s="12"] .ic'); need(await medal() && await page.evaluate("S.bulk.slots[12].includes(270275)&&S.bulk.slots[13].includes(270275)"), 'nor what is on your list, for both trinkets')
  await page.click('#list [data-c="270275"]'); need(await page.evaluate("!S.bulk.slots.flat().includes(270275)"), 'and a click takes it off both')
  await page.click('#nav button:has-text("Fight and buffs")')
  await page.click('[data-place="1"]'); need(await page.evaluate('S.setup.encounter.boss') == 0, 'another biome is a fight of your own')
  await page.evaluate(x => { S.setup = JSON.parse(x); changed() }, before); await dps()
  // the bags below the gear: an item changes places with what is worn there
  await page.evaluate("S.bulk.slots=S.bulk.slots.map(()=>[]);S.bag=[];carry(DB.items.filter(i=>fits(i,0)&&i.ph<=1&&i.il>=55&&i.id!=S.setup.gear[0].id).slice(0,3).map(i=>i.id))")
  await page.click('#nav button:has-text("Gear")'); await page.waitForFunction("Object.keys(BG).length==3", null, { timeout: 60000 })
  const helm = await page.evaluate('S.setup.gear[0].id'), next = await page.locator('#bags .own').first().getAttribute('data-own')
  await page.click('#bags .own >> nth=0')
  need(await page.evaluate('S.setup.gear[0].id') == next && await page.locator(`#bags [data-own="${helm}"]`).count() == 1 && await page.locator(`#bags [data-own="${next}"]`).count() == 0, 'an item from the bags changes places with the worn one')
  await page.click('.slot[data-s="0"] .ic'); need(/^on your list/.test(await page.innerText(`#list [data-i="${helm}"] small`)) && (await page.innerText('.slot[data-s="0"] small')).startsWith('Head'), 'and the item list says what is yours')
  await page.evaluate(x => { S.setup = JSON.parse(x); S.bulk.slots = S.bulk.slots.map(() => []); S.bag = []; changed() }, before); await dps()
  // gear sets: your own gear is kept, BiS does more than the set without raids, and the ranking knows both
  await page.evaluate('seekSets=window.seek0||seekSets;S.setup.gear[4]={id:0,ench:0,sfx:0};changed()'); const own1 = await page.evaluate('JSON.stringify(S.setup.gear)')
  await page.click('#nav button:has-text("Gear")'); await page.waitForFunction(cat ? "ownSet('bis')&&ownSet('early')" : "ownSet('bis')", null, { timeout: 400000 })
  const seen = {}; for (const w of ['early', 'bis']) { await page.click(`[data-set=${w}]`); await dps(); seen[w] = await page.evaluate('last.dps') }
  need(seen.bis > seen.early + 20 && await page.evaluate("S.setup.gear.every(g=>!g.id||canGet(I[g.id]))"), `BiS does ${seen.bis.toFixed(1)}, before raids ${seen.early.toFixed(1)}`)
  need(await page.evaluate("setOf('early').every(g=>!g.id||I[g.id].from.some(w=>w[0]!='raid'&&w[0]!='pvp'))"), 'the set before raids has nothing from raids')
  await page.click('[data-a=mine]'); await dps(); need(await page.evaluate('JSON.stringify(S.setup.gear)') == own1 && await page.evaluate('!S.set&&!S.mine'), 'and your own gear comes back')
  await page.click('.slot[data-s="4"]'); await page.waitForFunction("bd2Slot==4&&Object.keys(BD2).length>5&&document.querySelector('.it .king')", null, { timeout: 120000 })
  need(await page.evaluate("Object.values(BD2).every(d=>d<1.5)&&Object.values(D).some(d=>d>10)&&document.querySelectorAll('.it .king').length==1"), 'one chest is the best in the end, others help now')
  await page.click('[data-by=bis]'); need(await page.evaluate("!!document.querySelector('.it[data-i]:not([data-i=\"0\"])').querySelector('.king')"), 'sorted by BiS the best is on top'); await page.click('[data-by=now]'); await page.evaluate('seekSets=()=>{}')
  await page.evaluate(x => { S.setup = JSON.parse(x); changed() }, before); await dps()
  // talents: the crown is on the build that does the most, and a click gives what it says; a rotation of your own stays
  await page.click('#nav button:has-text("Talents")'); const builds = () => page.waitForFunction("BD.key==JSON.stringify({...S.setup,talents:0})&&simmed==JSON.stringify(S.setup)&&document.querySelector('.builds .king')", null, { timeout: 120000 })
  await builds(); need(await page.evaluate("(()=>{const v=[...document.querySelectorAll('[data-p]')].map(e=>[parseFloat(e.querySelector('i').textContent)||0,!!e.querySelector('.king svg')]),m=Math.max(...v.map(x=>x[0]));return v.every(x=>x[1]==(x[0]==m))})()"), 'the best build for the gear wears the crown')
  const king = parseFloat(await page.innerText('.builds .king')), says = await page.innerText('.builds button:has(.king) small'), texts = () => page.evaluate("[...document.querySelectorAll('.builds small')].map(e=>e.textContent).join()"), tiles = await texts(); await page.click('.builds button:has(.king)'); await builds()
  need(says == `Sets rotation:\n${await page.evaluate('rotName(S.setup.apl)')}`, `and the rotation it says: ${says.replace(/\s+/g, ' ')}`); need(await texts() == tiles, 'every build says its rotation, whichever is in use')
  need(await page.evaluate("document.querySelector('.builds .king').closest('button').getAttribute('aria-pressed')=='true'") && Math.abs(await page.evaluate('last.dps') - king) < 3, `a click on it gives its ${king} DPS`)
  const own = await page.evaluate("S.setup.apl+='\\n# mine'"); await page.evaluate('changed()'); await builds(); await page.click('.builds button:not([aria-pressed=true]):has(i:not(.dim))'); await dps()
  need(await page.evaluate('S.setup.apl') == own, 'a rotation of your own stays when you choose a build'); await page.evaluate(x => { S.setup = JSON.parse(x); changed() }, before); await dps()
  // loot: where better items come from. Raid: the best set for each boss from a list of items; one of them only works against demons
  await page.click('#nav button:has-text("Loot")'); await page.waitForFunction("LOOT.done.size==10&&document.querySelectorAll('#sk [data-face]').length>=23", null, { timeout: 300000 })
  const ways = await page.evaluate("JSON.stringify(Object.fromEntries([...document.querySelectorAll('[data-way]')].map(b=>[b.dataset.way,[...LOOT.best.values()].filter(x=>x.w.some(w=>w[0]==b.dataset.way)).length])))")
  need(Object.values(JSON.parse(ways)).length == 10 && Object.values(JSON.parse(ways)).every(n => n > 5), `every kind of place has items: ${ways}`)
  await page.evaluate("for(const w of ['0','1','2'])document.querySelector(`[data-way=\"${w}\"]`).click()"); need(await page.locator('#sk .col').count() == 0, 'switched off, the raids are gone')
  // in dungeon gear there is something better in the dungeons, one thing for each slot, and wearing it is worth what was said
  await page.evaluate("S.setup.gear=S.setup.gear.map((x,k)=>k==4||k==7?{id:0,ench:0,sfx:0}:x);S.ways=['dungeon','craft'];changed()"); await page.waitForFunction("LOOT.key==JSON.stringify(S.setup)&&LOOT.done.has('craft')&&document.querySelector('#rd [data-got]')", null, { timeout: 300000 })
  need(await page.evaluate("(()=>{const k=[...document.querySelectorAll('#rd section>.lr [data-got]')].map(x=>x.dataset.got.split('.')[2]);return k.includes('4')&&k.includes('7')&&k.length==[...LOOT.best.values()].filter(x=>x.d>.5&&x.w.some(w=>wayOn(w[0]))).length&&[...document.querySelectorAll('#rd section>.lr small')].every(x=>/^(Dungeons|Crafted), ./.test(x.textContent))&&document.querySelectorAll('#sk .col').length<=24})()"), 'everything better is listed, with where it is from')
  // one slot: for the buttons, the places and the list
  await page.click('[data-only="4"]'); need(await page.evaluate("(()=>{const k=[...document.querySelectorAll('#rd [data-got]')].map(x=>x.dataset.got.split('.')[2]),n=[...LOOT.best.values()].filter(x=>x.k==4&&x.d>.5&&x.w.some(w=>w[0]=='craft')).length;return k.length>0&&k.every(x=>x=='4')&&document.querySelector('[data-way=craft] small').textContent.startsWith(n+' better')})()"), 'only chests, everywhere')
  await page.click('[data-only="4"]'); need(await page.evaluate("new Set([...document.querySelectorAll('#rd [data-got]')].map(x=>x.dataset.got.split('.')[2])).size>1"), 'and all slots again')
  const took = await page.evaluate("(()=>{const x=document.querySelector('#rd section>.lr [data-got]'),i=x.dataset.got.split('.');x.click();return S.setup.gear[i[2]].id==i[0]})()"); need(took, '"I have it" wears the item')
  await page.evaluate(x => { S.setup = JSON.parse(x); S.bulk.slots = LAB.map(() => []); S.ways = undefined; changed() }, before)
  await page.evaluate('addItems([280573,22321,11815,280032,19289])'); await page.click('#nav button:has-text("Raid")'); await page.click('#rgo')
  await page.waitForFunction('PLAN&&!PLAN.run', null, { timeout: 180000 })
  need(await page.evaluate("PLAN.done&&!PLAN.err&&Object.keys(PLAN.rows).length==23&&PLAN.rows[3488].swaps.some(x=>x.g.id==280573)&&!PLAN.rows[3491].swaps.some(x=>x.g.id==280573)"), 'a trinket against demons is worn against the demons only')
  if (program) { const file = join(tmpdir(), `sets-${who}.txt`); writeFileSync(file, await page.evaluate('planText()')); console.log(execFileSync('lua5.1', ['addon/test_raid.lua', file], { encoding: 'utf8' }).trim()) }
  // rings and trinkets have two slots each: the small picture and the tooltip say which one a swap is for
  const tusk2 = page.locator('[data-col="3488"] .fly:has([data-i="280573"])'); need(await tusk2.locator('.was').count() == 1, 'a trinket above a boss shows the one it replaces')
  await tusk2.scrollIntoViewIfNeeded(); await page.waitForTimeout(800); await tusk2.locator('.ic').hover() // scrolling hides a tooltip
  need(/DPS as trinket [12]\s+instead of \S/.test(await page.innerText('#tip')), 'and names it')
  await page.click('[data-face="3488"]'); await page.click('#rwb'); await dps()
  need(await page.evaluate('S.setup.encounter.boss==3488&&S.setup.gear.some(g=>g.id==280573)&&PLAN.done'), 'and can be put on')
  await page.evaluate(x => { S.setup = JSON.parse(x); S.bulk.slots = LAB.map(() => []); S.bulk.only = false; changed() }, before); await dps()
  await page.evaluate("S.think=false;U.tab='Find the best';draw();run({...bulkReq(),mode:'all',space:{slots:S.setup.gear.map((g,k)=>k?[]:[g,{...g,ench:0}]),talents:[],apls:allRots()},fights:2048})")
  await page.waitForFunction('J&&J.v&&J.v.done', null, { timeout: 120000 })
  need(await page.evaluate('!J.v.error&&J.v.rows.length>1&&J.v.rows[0].dps>300'), 'a search ends with a ranking')
  const used = () => page.evaluate("$$('[data-use]').filter(b=>b.textContent=='In use'&&b.classList.contains('used')).map(b=>+b.dataset.use).join()"), row = await page.evaluate("+$('[data-why]').dataset.why"), mineRow = await used()
  await page.click(`[data-why="${row}"]`); await page.click('#vu')
  need(await used() == row && row != mineRow, 'using a result from its comparison marks it in the list')
  await page.click(`[data-use="${mineRow}"]`); need(await used() == mineRow, 'and the list leads back to the character from before')
  await page.evaluate("Object.assign(S.bulk,{lock:LAB.map((_,k)=>k).filter(k=>k!=9),free:false,allrot:false});bulkTab()")
  await page.click('[data-quick]:last-of-type'); await page.click('#run')
  await page.waitForFunction('J?.v?.done', null, { timeout: 120000 })
  need(await page.evaluate('!J.v.error&&J.v.rows.length>1&&J.v.rows.every(r=>r.gear[9].ench==8737)'), 'a search keeps its rules')
  need(await page.evaluate('J.v.rows.every(r=>r.gear.every((g,k)=>g.ench==S.setup.gear[k].ench||(EN(g.ench,k)?.ph||1)<=1))'), 'and takes no enchant that is not in the game yet')
  await page.evaluate("Object.assign(S.bulk,{lock:[],must:{talents:[],items:[],enchants:[],stats:[]}});addItems(DB.items.filter(i=>i.s=='trinket'&&i.ph<=1&&fits(i,12)&&i.id!=S.setup.gear[12].id&&i.id!=S.setup.gear[13].id).slice(0,3).map(i=>i.id));bulkTab()")
  // a resistance: the dropdown has it, and it comes from the enchants if the items stay
  await page.selectOption('#rk', 'stats'); await page.selectOption('#r1', 'fire'); need(/from your items and enchants/.test(await page.innerText('#r3')), 'resistances can be asked for'); await page.fill('#r2', '50'); await page.click('#radd')
  await page.evaluate("S.bulk.lock=[...LAB.keys()];save();bulkTab()"); await page.click('#run'); await page.waitForFunction('J?.v?.done', null, { timeout: 180000 })
  need(await page.evaluate("!J.v.error&&J.v.rows.every(r=>r.gear.reduce((n,g,k)=>n+(I[g.id]?.st.fire||0)+(SF(g)?.[2].fire||0)+(EN(g.ench,k)?.st.fire||0),0)>=35)"), 'and the search finds them'); await page.evaluate("Object.assign(S.bulk,{lock:[],must:{talents:[],items:[],enchants:[],stats:[]}});bulkTab()")
  // what was chosen for all items does not go on working unseen once only the list counts
  await page.selectOption('#mph', '9'); await page.selectOption('#mph', 'list'); await page.check('#fe'); await page.click('#run')
  await page.waitForFunction('J?.v?.done', null, { timeout: 120000 })
  need(await page.evaluate('!J.v.error&&J.v.rows.length>3&&J.v.rows.every(r=>r.gear.every((g,k)=>k>9&&k<14||g.id==S.setup.gear[k].id))'), 'a search among the items on the list touches no other')
  need(await page.evaluate('J.v.rows.every(r=>r.gear.every((g,k)=>g.ench==S.setup.gear[k].ench||(EN(g.ench,k)?.ph||1)<=1))'), 'nor an enchant that is not in the game yet')
  await page.evaluate('S.bulk.phase=1;save()')
  await page.click('#nav button:has-text("Rotation")'); await page.click('#easy'); await page.waitForFunction('EZ?.v?.fights>4e5||EZ?.v?.done', null, { timeout: 120000 })
  // the Stop button stays the same one while the search goes on, or clicks get lost; it can also be over before the click
  if (!await page.evaluate('EZ.v.done')) {
    await page.evaluate("$('#ezstop').first=1"); const n = await page.evaluate('EZ.v.fights'); await page.waitForFunction(n => EZ.v.done || EZ.v.fights > n, n, { timeout: 60000 })
    need(await page.evaluate("EZ.v.done||$('#ezstop').first==1"), 'the Stop button stays in place'); await page.evaluate("$('#ezstop')?.click()")
  }
  await page.waitForSelector('[data-ez]', { timeout: 120000 }); const old = await page.evaluate('S.setup.apl')
  await page.click('#ezuse'); await dps()
  need(await page.evaluate("$$('[data-ez]').length&&$$('#plain>li').length==$$('.ez .on button')[0].textContent.split(' ')[0]&&!$$('#plain .off').length"), 'a rotation with fewer rules can be found and used')
  await page.evaluate(x => { S.setup.apl = x; changed() }, old); await dps()
  await page.evaluate('simulate(2e5,rain(2e5))')
  need(await page.evaluate('last.fights==2e5&&Math.abs(last.dps/last.exact.dps-1)<.003'), 'a long simulation ends')
  for (const [b, rows, what] of [['weights', '.climb.over [role=row]', 'stat weights'], ['worth', '.pot~table tr', 'buff values'], ['slips', '.slips.over [role=cell]', 'what mistakes cost']]) {
    await page.click(`[data-a=${b}]`)
    await page.waitForFunction(q => document.querySelectorAll(q).length > 9, rows, { timeout: 60000 })
    need(!await page.evaluate("$('#dlg').open"), `${what} end with a list`)
  }
  await page.evaluate('S.setup.buffs.kings=!S.setup.buffs.kings;changed()'); await dps(); await page.click('[data-a=versus]')
  await page.waitForFunction("$('.vt')&&$('#vb').textContent.match(/From ([\\d,]+)/)?.[1].replace(/,/g,'')>3e4", null, { timeout: 120000 })
  const col = await page.evaluate("[...document.querySelectorAll('.vt tr')].slice(1).map(r=>parseFloat(r.cells[3].textContent.replace('−','-')))"), all = col.pop()
  need(col.length > 3 && Math.abs(all) > 5 && Math.abs(col.reduce((s, x) => s + x, 0) - all) < .06 * col.length, `the comparison splits ${all} DPS into ${col.length} lines that add up`)
  await page.click('#dlg [data-x] >> nth=-1')
  await page.evaluate("$('#reset').click();$('#rsy').click()")
  if (program) { // the rankings go into the addon, and the character comes back from it; one item has a random suffix
    await page.evaluate("(()=>{const i=DB.items.find(i=>i.s=='wrist'&&sfx(i).length&&i.il>=50),g=S.setup.gear[5];g.id=i.id;g.sfx=sfx(i)[0][0];changed()})()"); await dps()
    const sent = await page.evaluate('JSON.stringify([S.setup.gear.map(g=>[g.id,g.ench,g.sfx]),S.setup.talents,S.setup.race])'), file = join(tmpdir(), `rankings-${who}.txt`)
    await page.evaluate("navigator.clipboard.writeText=async t=>{window.copied=t}"); await page.click('#ex'); await page.click('#iar')
    await page.waitForFunction("/^[1-9]/.test($('#iaw p')?.textContent)", null, { timeout: 60000 }); need(await page.locator('.sky .foot').count() == 17, 'the ranking shows every slot while it runs')
    await page.waitForFunction("$('#iar').textContent=='Copy the rankings'", null, { timeout: 300000 }); await page.click('#iar')
    need(/^All [\d,]+ items/.test(await page.innerText('#iaw p')), 'and says when all are ranked'); writeFileSync(file, await page.evaluate('copied')); console.log(execFileSync('lua5.1', ['addon/test.lua', file], { encoding: 'utf8' }).trim())
    await page.click('#dlg [data-x] >> nth=-1'); await page.evaluate("$('#reset').click();$('#rsy').click()")
    await page.click('#io'); await page.fill('#iot', readFileSync(file + '.json', 'utf8')); await page.click('[data-all="1"]'); await page.click('#ioi'); await page.waitForFunction("!$('#dlg').open")
    need(await page.evaluate('JSON.stringify([S.setup.gear.map(g=>[g.id,g.ench,g.sfx]),S.setup.talents,S.setup.race])') == sent, 'a character exported by the addon arrives as it was, with its random suffix')
    need(await page.evaluate('S.bulk.slots.flat().length') > 0, 'and what is in the bags is on the list')
    await page.click('#nav button:has-text("Gear")'); need(await page.locator('#bags .own').count() > 0 && (await page.innerText('#bags')).includes('In your bags'), 'and below the gear')
    await page.evaluate("$('#reset').click();$('#rsy').click()")
  }
  const mine = await page.evaluate("S.setup.gear.map(g=>g.id?{id:g.id,enchant:g.ench}:null)"), was = await page.evaluate('S.setup.talents')
  mine[16] = { id: relic }; mine[1] = { id: 999999 }; mine[14] = { ...mine[14], enchant: 8721 }
  await page.click('#io'); await page.fill('#iot', JSON.stringify({ class: who, flavor: 'forever', gear: { items: mine }, race, talents }))
  await page.click('[data-all=""]')
  need((await page.innerText('.gone')).includes('999999'), 'the import names an item that it does not know')
  need(!(await page.innerText('#iop')).includes('8721'), 'but knows an enchant that adds no damage')
  await page.click('#ioi'); await page.waitForFunction("!$('#dlg').open")
  need(await page.evaluate(([t, id]) => S.setup.talents == t && S.setup.gear[16].id == id && !S.setup.gear[1].id && S.setup.gear[4].ench > 0, [was, mine[16].id]), 'importing only items leaves the talents alone')
  await page.click('#nav button:has-text("Gear")'); need((await page.innerText('.slot[data-s="14"] small')).includes('Recovery'), 'which then stands on the weapon')
  // the addon leaves suffixes out: asked for once, known the next time
  const neck = [...mine]; neck[1] = { id: 12046 }; const say = JSON.stringify({ class: who, flavor: 'forever', gear: { items: neck } })
  await page.click('#io'); await page.fill('#iot', say); await page.waitForSelector('[data-ask]'); await page.selectOption('[data-ask]', '12727')
  need(await page.evaluate(() => S.sfx[12046] == 12727), 'the import asks for a suffix'); await page.fill('#iot', ''); await page.fill('#iot', say)
  need(await page.waitForFunction(() => document.querySelector('[data-ask]')?.value == '12727', null, { timeout: 5000 }), 'and remembers it'); await page.click('#dlg [data-x]')
  await page.click('#io'); await page.click('#iou')
  need(await page.evaluate('S.setup.gear[1].id>0'), 'an import can be undone')
  if (!cat) { await page.click('#cls a:has-text("Feral druid")'); await page.waitForURL(home); await page.waitForSelector('.dps', { timeout: 60000 }); need(await dps() > 300 && await page.evaluate("INFO.class=='cat'"), 'the switch leads back to the cat, which kept its own character') }
  need(!wrong.length, 'no errors on the page')
} catch (e) { console.error('failed:', e.message, ...wrong); process.exitCode = 1 } finally { await browser.close(); server?.close() }
