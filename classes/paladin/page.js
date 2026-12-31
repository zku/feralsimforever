// What the page says about the retribution paladin, and what is particular to it there. Goes into ui/index.html.
PAGES.paladin={title:'Paladin',one:'paladin',cls:'paladin',spec:'retribution',icon:'classicon_paladin',accent:'#f48cba',slot16:'Libram',off:'Off-hand',store:'feralsim-paladin',fights:32768,
  raid:[13512,12451,12460,8410,250071,12217,18262,250351,12820,13444,12662],
  extra:[{id:13444,n:'Major Mana Potion',type:1,d:'1350 to 2250 mana when low'},{id:12662,n:'Demonic Rune',type:91,d:'900 to 1500 mana when low'}],
  trees:['spell_holy_holybolt','spell_holy_devotionaura','spell_holy_auraoflight'],power:'Mana',
  up:i=>[['Seal up',pc(i.seal_up)],['Judgement on the boss',i.crusader_up>.0005?pc(i.crusader_up):null],['Vengeance on average',i.vengeance>.005?i.vengeance.toFixed(1)+' stacks':null],['Judgements',i.judges.toFixed(1)],['Seal of Command cast',i.seals[1]],['Seal of Righteousness cast',i.seals[2]],['Seal of Fury cast',i.seals[4]],['Stored copies lost at 3',i.echo_lost],['Divine Favor',i.favors],['Swift Judgement',i.swifts],['Mana potions',i.potions],['Runes',i.runes],['Mana spent',i.mana_spent.toFixed(0)],['Mana at the end',i.mana_end.toFixed(0)]].filter(x=>x[1]!==null&&(typeof x[1]!='number'||x[1]>.005)).map(([n,v])=>[n,typeof v=='number'?v.toFixed(1):v]),
  sheet:['Your character',s=>[['Strength',s.str],['Agility',s.agi],['Intellect',s.int],['Spirit',s.spi],['Attack power',s.ap],['Holy spell power',s.sp],['Crit',s.crit.toFixed(2)+'%'],['Spell crit',s.scrit.toFixed(2)+'%'],['Hit',s.hit.toFixed(2)+'%'],['Spell hit',s.shit.toFixed(2)+'%'],['Expertise',s.exp.toFixed(2)+'%'],['Haste',s.haste.toFixed(1)+'%'],['Armor penetration',s.arp],['Weapon',`${s.weapon_min} to ${s.weapon_max}`],['Mana',s.mana]]],
  slips:[['judge_ms','Judgement late'],['seal_ms','Seal changed late']],
  sloppy:['Loses a quarter of a second per button and is late with Judgement and the seals.','Long pauses, late Judgements and seals, and a wrong button now and then.'],
  early:'A wrong button is Consecration for Holy Strike, or one seal for the other, and the other way round.',
  checked:'Mana costs, cooldowns, the last 20% for Hammer of Wrath and undead or demons for Exorcism are checked on their own.',
  options:[['behind','You stand behind the boss']],
  own:[['approach','Start 25 yards away and run in']],
  pick:[['judge_for','You keep on the boss',[['crusader','Judgement of the Crusader'],['wisdom','Judgement of Wisdom'],['light','Judgement of Light'],['none','no judgement of your own']]]],
  lanes:[['Command','#f4a259',/^Seal of Command  /],['Right.','#8fc7ff',/^Seal of Righteousness  /],['Fury','#d8574b',/^Seal of Fury  /],['Judge','#ffd26a',/^Judgement of /],['Strike','#f48cba',/^Holy Strike/],['Shock','#fff2b8',/^Holy Shock/],['Consecr.','#c9a227',/^Consecration cast/],['Hammer','#ff7a5c',/^Hammer of Wrath/],['Exorcism','#b978f2',/^Exorcism/],['Copies','#8fd6a8',/\(Echo\)/]],
  bars:['Seal of Command','Consecration'],mark:/^(Hammer of Wrath|Divine Favor)$/,marks:'Hammer of Wrath or Divine Favor',count:[['Judgements','Judgement'],['Holy Strikes','Holy Strike'],['Consecrations','Consecration']],
  dice:'the first swing of each rolls the same number, and so on',
  help:[['mana','what you have now'],['mana.missing','how much mana you are below full'],['fight.left, time','seconds until the boss dies, and since the pull'],['seal.command, seal.righteousness, seal.fury','the seal you have on'],['seal.crusader','the seal of the judgement you keep on the boss, also if that is Wisdom or Light'],['seal.missing, seal.remains','no seal is on; seconds it still lasts'],['crusader.missing, crusader.remains','the judgement you keep is not on the boss; seconds it still has'],['echo.command, echo.righteousness, echo.fury','stored copies of a seal from Unsealed Wrath, 0 to 3'],['echo.remains','seconds until the stored copies fade'],['swing.in, swing.ago','seconds until your next swing, and since the last'],['judge.after_swing, seal.after_swing','how long after your next swing Judgement is ready, or the seal ends'],['vengeance, vengeance.remains','stacks of Vengeance, and seconds left'],['judge.cd, strike.cd, consecration.cd, shock.cd, exorcism.cd, hammer.cd, favor.cd, swift.cd, potion.cd, rune.cd','seconds until it is ready again, 0 when it is'],['execute, execute.in','the boss has 20% of its health left; seconds until then'],['favor.up','Divine Favor waits for your next Holy Shock'],['buff.remains','seconds left on your longest trinket or proc']],
  consts:'cost.judge, cost.strike, cost.consecration, cost.shock, cost.exorcism, cost.hammer, cost.command, cost.righteousness, talent.command, talent.unsealed_wrath, talent.holy_shock, talent.vengeance, undead_or_demon, two_handed, weapon.speed, assigned (you keep a judgement on the boss), judge.full_cd, strike.full_cd, shock.full_cd, gcd.full, hammer.cast, fight.length, mana.max',
  sayActions:'judge, command, righteousness, fury, crusader (the seal of the judgement you keep), strike, consecration, shock, exorcism, hammer, favor, swift, potion, rune, pool (wait: nothing below it is pressed)',
  acts:{judge:'Judgement',strike:'Holy Strike',consecration:'Consecration',shock:'Holy Shock',exorcism:'Exorcism',hammer:'Hammer of Wrath',command:'Seal of Command',righteousness:'Seal of Righteousness',crusader:'Seal for the judgement you keep',fury:'Seal of Fury',favor:'Divine Favor',swift:'Swift Judgement',potion:'Mana Potion',rune:'Demonic Rune',pool:'Wait',wait:'Wait'},
  aka:{judgement:'judge',holy_strike:'strike',holy_shock:'shock',hammer_of_wrath:'hammer',seal_of_command:'command',seal_of_righteousness:'righteousness',seal_of_the_crusader:'crusader',seal_of_fury:'fury',divine_favor:'favor',swift_judgement:'swift',mana_potion:'potion'},
  hot:[],cds:{judge:'Judgement',strike:'Holy Strike',consecration:'Consecration',shock:'Holy Shock',exorcism:'Exorcism',hammer:'Hammer of Wrath',favor:'Divine Favor',swift:'Swift Judgement',potion:'Mana Potion',rune:'Demonic Rune',holy_strike:'Holy Strike',holy_shock:'Holy Shock',divine_favor:'Divine Favor'},
  yes:{'seal.command':['Seal of Command is on','Seal of Command is not on'],'seal.righteousness':['Seal of Righteousness is on','Seal of Righteousness is not on'],'seal.fury':['Seal of Fury is on','Seal of Fury is not on'],'seal.crusader':['the seal of your judgement is still on','the seal of your judgement is off'],'seal.any':['a seal is on','no seal is on'],'favor.up':['Divine Favor is on','Divine Favor is not on']},
  short:{'seal.missing':'(not seal.any)','crusader.missing':'(crusader.remains<=0)','execute':'(execute.in<=0)'},
  /// What the numbers of a rotation mean in words; `lasts`, `dot` and `secs` come from the page.
  say({lasts,dot,secs}){
    const copies=n=>{const c=v=>`${v} stored cop${v==1?'y':'ies'} of ${n}`;return[v=>v>=3?`you have 3 stored copies of ${n}`:`you have at least ${c(v)}`,v=>v<=0?`you have a stored copy of ${n}`:`you have more than ${c(v)}`,v=>v<=0?`you have no stored copy of ${n}`:`you have at most ${c(v)}`,v=>v<=1?`you have no stored copy of ${n}`:`you have fewer than ${c(v)}`,v=>v?`you have exactly ${c(v)}`:`you have no stored copy of ${n}`]}
    const after=(n,is)=>[v=>v?`${n} ${is} at least ${secs(v)} after your next swing`:`${n} ${is} only after your next swing`,v=>v?`${n} ${is} more than ${secs(v)} after your next swing`:`${n} ${is} only after your next swing`,v=>v?`${n} ${is} at most ${secs(v)} after your next swing`:`${n} ${is} before your next swing`,v=>v?`${n} ${is} less than ${secs(v)} after your next swing`:`${n} ${is} before your next swing`]
    return{'seal.remains':lasts('your seal'),'crusader.remains':dot('your judgement'),'echo.remains':lasts('the stored copies'),'vengeance.remains':lasts('Vengeance'),
      'echo.command':copies('Seal of Command'),'echo.righteousness':copies('Seal of Righteousness'),'echo.fury':copies('Seal of Fury'),
      vengeance:[v=>`Vengeance has at least ${v} stacks`,v=>`Vengeance has more than ${v} stacks`,v=>`Vengeance has ${v} stacks or fewer`,v=>`Vengeance has fewer than ${v} stacks`],
      'swing.in':[v=>`your next swing is at least ${secs(v)} away`,v=>`your next swing is more than ${secs(v)} away`,v=>`your next swing comes within ${secs(v)}`,v=>`your next swing comes in less than ${secs(v)}`],
      'swing.ago':[v=>`your last swing was at least ${secs(v)} ago`,v=>`your last swing was more than ${secs(v)} ago`,v=>`your last swing was at most ${secs(v)} ago`,v=>`your last swing was less than ${secs(v)} ago`],
      'judge.after_swing':after('Judgement','is ready'),'seal.after_swing':after('your seal','ends'),
      'execute.in':[v=>`the boss is at least ${secs(v)} away from 20% health`,v=>v?`the boss is more than ${secs(v)} away from 20% health`:'the boss has more than 20% health',v=>v?`the boss reaches 20% health within ${secs(v)}`:'the boss has 20% health or less',v=>`the boss reaches 20% health in less than ${secs(v)}`],
      gcd:[v=>`the global cooldown lasts at least ${secs(v)} more`,v=>v?`the global cooldown lasts more than ${secs(v)} longer`:'the global cooldown is running',v=>v?`the global cooldown ends within ${secs(v)}`:'the global cooldown is over',v=>`the global cooldown ends in less than ${secs(v)}`]}},
  facts:{'talent.command':['it needs the talent Seal of Command','only without the talent Seal of Command'],undead_or_demon:['only against undead and demons','only against anything but undead and demons'],two_handed:['it needs a two-hander','only without a two-hander'],assigned:['you have to keep a judgement on the boss','only if you keep no judgement on the boss']},
  fight:['encounter','judge_for','approach','extra','extra_dps'],
  icons:{'Extra attacks':'inv_sword_27'},
  /// The log of one paladin as events, with mana, Vengeance, the seal, Consecration and damage over time.
  follow(x){
    const E=[],max=last?.sheet.mana||4000,en=[[-9,max]],cp=[[-9,0]],bl=[[],[]],ab={};let tot=0,seal=null,v=0,till=-9
    const hit=/^(Auto attack|Windfury Totem|Seal of (?:Command|Righteousness|Fury)(?: \(Echo\))?|Holy Strike|Judgement of (?:Command|Righteousness|Fury)|Consecration|Holy Shock|Exorcism|Hammer of Wrath|Extra attacks) (?:(crit|glance) )?(\d+)/
    const avenged=T.some((t,i)=>t.t.some((y,j)=>y.n=='Vengeance'&&parseT(S.setup.talents)[i][j]))
    for(const[t,m]of x.lines){let e={t,k:'',dmg:0},q
      const n=/\[mana (\d+)/.exec(m);if(n)en.push([t,+n[1]])
      if(q=hit.exec(m)){e={t,k:q[1]=='Windfury Totem'?'Windfury':q[1]=='Consecration'?'Consecration tick':q[1],crit:q[2]=='crit',dmg:+q[3]};if(/^Judgement/.test(q[1])){e.g=q[1];e.k='Judgement'}
        if(e.crit&&avenged&&q[1]!='Consecration'){if(t>till)v=0;v=Math.min(5,v+1);till=t+30;cp.push([t,v])}}
      else if(q=/^(Auto attack|Holy Strike|Judgement of \w+|Holy Shock|Exorcism|Hammer of Wrath|Seal of \w+(?: \(Echo\))?|Windfury Totem|Extra attacks) (missed|dodged|avoided)/.exec(m))e={t,k:q[1].replace(/^Judgement.*/,'Judgement').replace(' Totem',''),miss:q[2]=='dodged'?'dodge':'miss',dmg:0}
      else if(q=/^(Seal of .*?)  \[/.exec(m)){e.k=q[1];if(seal)seal[1]=t;seal=null;if(q[1]=='Seal of Command')bl[0].push(seal=[t,x.end||1e3])}
      else if(/^Consecration cast/.test(m)){e.k='Consecration';bl[1].push([t,t+8.6])}
      else if(/^Judgement of/.test(m))e.k='Judgement'
      else if(/^(Mana potion|Rune)$/.test(m)){e.k='drink';e.n=m}else if(m=='Divine Favor')e.k=m
      else if(q=/^(.*) gained$/.exec(m)){e.k='gain';e.n=q[1]}else if(/ faded$|^Used /.test(m))continue
      else if(q=/^(.*?)( tick)? (\d+)(?:  \[|$)/.exec(m)){e.k='proc';e.n=q[1];e.dmg=+q[3]}
      tot+=e.dmg;e.sum=tot;const g=e.g||(e.k=='proc'?e.n:e.k.replace(' tick',''));if(e.dmg)ab[g]=(ab[g]||0)+e.dmg;e.g=g;E.push(e)}
    const end=tot/x.dps;for(const s of bl[0])s[1]=Math.min(s[1],end)
    return{E,en,cp,bl,ab,tot,mean:x.mean,dps:x.dps,max,at:t=>en[Math.max(0,upto(en,t)-1)][1]}
  }}
