// What the page says about the feral druid, and what is particular to it there. Goes into ui/index.html.
PAGES.druid={title:'Feral druid',one:'cat',cls:'druid',spec:'feral',icon:'ability_druid_catform',accent:'#ff8a24',slot16:'Idol',off:'Held in off-hand',store:'feralsim',fights:65536,
  raid:[13452,247755,12451,12460,8412,250072,12217,12643,274274,13442,7676,12662],
  extra:[{id:7676,n:'Thistle Tea',type:90,d:'fills energy'},{id:13444,n:'Major Mana Potion',type:1,d:'1350 to 2250 mana when low'},{id:12662,n:'Demonic Rune',type:91,d:'900 to 1500 mana when low'}],
  trees:['spell_nature_starfall','ability_racial_bearform','spell_nature_healingtouch'],
  up:i=>[['Rip on the boss',pc(i.rip_up)],['Rake on the boss',pc(i.rake_up)],['Shifting Power',i.shifts.toFixed(1)],['Clearcasting procs',i.omen.toFixed(1)],['Innervates',i.innervates.toFixed(2)],['Mana at the end',i.mana_end.toFixed(0)]],
  sheet:['In Cat Form',s=>[['Strength',s.str],['Agility',s.agi],['Intellect',s.int],['Spirit',s.spi],['Attack power',s.ap],['Crit',s.crit.toFixed(2)+'%'],['Hit',s.hit.toFixed(2)+'%'],['Expertise',s.exp.toFixed(2)+'%'],['Haste',s.haste.toFixed(1)+'%'],['Armor penetration',s.arp],['Paw damage',`${s.weapon_min} to ${s.weapon_max}`],['Mana',s.mana]]],
  slide:['Shifting Power late','Bleeds noticed late','Bleeds refreshed too early'],
  sloppy:['Loses a quarter of a second per button and sees a dropped bleed a second late.','Long pauses, late bleeds and shifts, and a wrong button now and then.'],
  early:'Too early means that a bleed is put up again in its last 3 seconds, which loses a tick. A wrong button is Rake for Shred or Claw, Bite for Rip, or the other way round.',
  options:[['behind','You stand behind the boss'],['bleed_active','Someone else keeps a bleed on the boss'],['bleed_immune','The boss cannot bleed']],
  own:[['prowl','Open from Prowl'],['pummeler','Open with the Manual Crowd Pummeler, then change weapons'],['prepull_clearcasting','Start with Clearcasting'],['bite_book','Ferocious Bite rank from the book']],
  // lanes of the strip of one fight
  lanes:[['Rip','#d8574b',/^Rip (applied|avoided)/],['Rake','#e08a80',/^Rake \(hit\)/],['Shred','#ff8a24',/^Shred/],['Claw','#ffb872',/^Claw/],['Bite','#f4e3b2',/^Ferocious/],['Shift','#6fb7e0',/^Shifting/],['Omen','#8fd6a8',/Clearcasting/]],
  // head to head: what is kept up, the marked button, what is counted
  bars:['Rip','Rake'],mark:/^Shifting Power/,marks:'Shifting Power',count:[['Shifting Power','Shifting Power'],['Rips','Rip'],['Bites','Ferocious Bite']],
  dice:'the first special attack of each rolls the same number, and so on',
  help:[['energy, cp, mana','what you have now; cp is combo points'],['mana.missing','how much mana you are below full'],['fight.left, time','seconds until the boss dies, and since the pull'],['rip.missing, rake.missing, ff.missing','the bleed, or Faerie Fire, is not on the boss'],['rip.remains, rake.remains, ff.remains','seconds it still has on the boss'],['rip.down, rake.down','seconds since you noticed the bleed is gone'],['clearcasting, stealth','the next ability is free; you are in Prowl'],['shift.cd, innervate.cd, tea.cd, potion.cd, rune.cd, ff.cd','seconds until it is ready again, 0 when it is'],['buff.remains','seconds left on your longest trinket, proc or racial bonus']],
  consts:'cost.shred, cost.claw, cost.rake, cost.rip, cost.bite, cost.shift, talent.blood_frenzy, talent.predatory_discipline, talent.shredding_attacks, talent.ferocity, talent.shifting_power, behind, bleed_immune, fight.length, mana.max',
  sayActions:'shred, claw, rake, rip, bite, shift, ff, ravage, innervate, tea, potion, rune, pool (wait: nothing below it is pressed)',
  acts:{shred:'Shred',claw:'Claw',rake:'Rake',rip:'Rip',bite:'Ferocious Bite',shift:'Shifting Power',ff:'Faerie Fire',ravage:'Ravage',innervate:'Innervate',tea:'Thistle Tea',potion:'Mana Potion',rune:'Demonic Rune',pool:'Wait and let energy build',wait:'Wait and let energy build'},
  aka:{ferocious_bite:'bite',shifting_power:'shift',faerie_fire:'ff',thistle_tea:'tea',mana_potion:'potion'},
  hot:['rip','Rip','rake','Rake','ff','Faerie Fire'],cds:{shift:'Shifting Power',innervate:'Innervate',tea:'Thistle Tea',potion:'Mana Potion',rune:'Demonic Rune',ff:'Faerie Fire'},
  yes:{clearcasting:['Clearcasting is up','Clearcasting is not up'],stealth:['you are in Prowl','you are not in Prowl']},
  short:{'rip.missing':'(rip.down>=0)','rake.missing':'(rake.down>=0)','ff.missing':'(ff.remains<=0)'},
  fight:['encounter','prowl','pummeler','prepull_clearcasting','bite_book','extra','extra_dps'],
  // what comparing with Warcraft Logs has shown, in totals
  lessons:`<section class="panel"><h2>What real cats do</h2><p>From 890 ranked kills on Warcraft Logs, December 2026, each simulated with the player's own gear, talents and fight length.</p>
  <div class="g2"><div><table class="small"><tr><th>Boss</th><th>Fights</th><th>Real against simulated</th></tr>${[['Bandalar',99,105],['Anara Chillwind',89,103],['Ancient of Decay',100,101],['Old Gloomlurker',100,100],['Sylvestris Dusksong',100,96],['Kathris the Haunted',99,94],['Gharalis the Abyssal',100,87],['Onyxia',100,85],['Time-Lost Battalion',100,84]].map(([n,f,p])=>`<tr><td>${n}</td><td>${f}</td><td>${p}%</td></tr>`).join('')}</table><p class="small dim" style="margin:10px 0 0">The table shows the median player, without 3 fights whose talents could not be read. Above 100% the fight adds something, such as explosives and other targets. Below, the cat has to move or wait. Rankings hold each player's best kill, so this is how good evenings go.</p></div>
  <ul style="margin:0;padding-left:20px;line-height:1.45"><li>Nearly everybody plays the Shred build. A third of them leave out Feral Charge for a second point in Nature's Reach. With gear that is short of hit, that is worth about 12 DPS.</li>
  <li>If another druid in the group has Leader of the Pack, you can leave it out and lose nothing, as 98 of them do.</li>
  <li>750 of the 890 drink Mighty Rage, 38 Major Frenzy. They are right: for a cat it adds 1 to 2 DPS more.</li>
  <li>633 have Flask of Natural Aggression, about 17 DPS in Hyjal and the Barrow Deeps, where it works.</li>
  <li>617 throw explosives, most of them Goblin Sapper Charge. They work in Cat Form and add 6 to 10 DPS on the boss in a fight of 100 seconds.</li>
  <li>256 start with the Manual Crowd Pummeler and change weapons after 30 seconds: 5 to 10 DPS over 100 seconds, less the better your real weapon is. You can switch both on under Fight and buffs.</li>
  <li>They put Rip up with 5 combo points nine times out of ten and Bite with 5 and about 65 energy. That is what the simulator recommends too.</li>
  <li>They press Shifting Power every 9.5 seconds. Every 8.2 would be possible.</li>
  <li>They spend a third of their Clearcasting on Rake, Rip or Bite. On Shred it saves the most energy.</li></ul></div></section>`}
