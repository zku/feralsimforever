# Guide

What the tabs and buttons do, in more detail than the [readme](../README.md).

- [Your character](#your-character)
- [Find the best](#find-the-best)
- [Rotations](#rotations)
- [Why is it better?](#why-is-it-better)
- [How well do you play?](#how-well-do-you-play)
- [Boss, type and biome](#boss-type-and-biome)
- [Loot](#loot)
- [Raid](#raid)
- [New game data](#new-game-data)

The addon has [its own page](../addon/README.md).

## Your character

*Import* takes the text of the [addon](../addon/README.md), of the [WowSims Exporter](https://www.curseforge.com/wow/addons/wowsimsexporter) addon or a wowsims JSON export, shows what is in it and lets you choose what to take over: everything, or only the items and enchants, so that soloing talents stay out. Items it does not know are named. The WowSims Exporter does not say which random suffix an item has ("of the Tiger"): Forever keeps it among the bonus ids of the item link. So the import asks for it, and remembers the answer for the next time. An item without its suffix is marked on the Gear tab. What is in your bags appears below your gear on the Gear tab, with the DPS that each item would add. A click puts it on, and what you wore goes into the bags. The next import replaces them. The item box takes any text with item ids or names.

`Reset` at the top puts the whole character back to the defaults, or only its buffs, consumables and fight, and can be undone until the page is reloaded. The page keeps your last character between versions.

Above your gear are four sets to switch between. **My gear** is yours; the others leave it alone, and a click brings it back.

- **BiS**: the best of everything that is in the game now, raids and PvP ranks included.
- **Before raids**: the best from dungeons, professions, reputation, quests, vendors and the world.
- **wowsims**: the set that wowsims starts with, if it is not the same as *Before raids*.

The first two are for your talents, race, buffs, rotation and boss. The page comes with a set for each talent build and shows it at once. Behind the page it then looks for what is better for you, and remembers it. What only the other faction can get is left out.

The list of items has two numbers. **Now** is what an item changes if you put it on, with everything else as you wear it. **In BiS** is how far it is behind the best one for that slot once everything else is BiS too. So something can help now (+12) and still not be what you want in the end (−3), and what you wear can be the piece you keep, although others help more today. A crown is the best one; *as good* is less than 1 DPS behind. Of two rings or trinkets, an item takes the place of the one that is missed less. Click *Now* or *In BiS* to sort. Pieces of your BiS set have a gold frame in your gear and a crown on *Loot*.

*Talents* starts with the best build for each way to play, such as Combat with Venom or Hemorrhage: those of wowsims, or a better one that this simulator found. Each shows its DPS with your gear and buffs, and the crown is on the one that does the most. The number is with the rotation that suits the build best, and a click sets both: each build says below its number which one. If you wrote or changed your rotation yourself, that one is used and stays.

Icons are loaded by your browser from Wowhead's image server. Without internet the frames stay empty and everything else works. About 400 of the newest items have no icon in the data and show a typical one of their kind.

## Find the best

- Searches every item in the game: climbs to the best gear, enchants, talents and rotation, from a Shred and a Claw build, and can tune the rotation's numbers too. *Keep all* leaves every item as it is, to find the talents and rotation for the gear you wear. For only one of them, untick the others: with just *Find the best rotation* you get a ranking of all of them.
- *Must have*: talents, items, enchants or a minimum of a stat that every result has to have, such as 2 of 2 in Feral Swiftness or a speed enchant on the boots. The search finds the best of everything else around it. Resistances can be asked for too, such as 50 Fire Resistance for a fight that needs it: the search takes it from wherever it costs the least DPS, be it an enchant, an item, a random suffix ("of Fire Resistance") or a set bonus. Only these count; what Gift of the Wild, totems, auras, potions or your race add comes on top.
- *Items: only those on my list*: the same search for the items in your bags, or for choosing between a few. Every combination of them with what you wear is tried. The addon's text puts what is in your bags on the list; the + beside an item on the Gear tab adds any other.

It does not change consumables or buffs. Enchants that another one beats in every stat are dropped first; about one to twelve per slot remain. Items and enchants are then changed one at a time, and what came close is tried in every combination. On three characters this found the same enchants as simulating all 54,000 to 415,000 combinations. Phase 1 or all phases can be chosen, and enchants can be left alone.

*Watch it think*, beside a running search, draws every character it tries as a dot, the best one in the middle.

Food and drinks give one buff (Well Fed), so only one of them counts; Dragonbreath Chili goes beside it. For each stat the strongest elixir, scroll or Juju counts. Explosives are thrown when nothing else can be pressed, in Cat Form too. Weapon oils are not simulated.

## Rotations

The Rotation tab shows the list in plain words beside its text, with your talents and costs filled in and the lines that can never apply in grey, with the reason. Rotations saved with the shorter names of earlier versions (`left`, `last_rake`, `funded`, ...) are translated when they are loaded.

*Make it easier* looks for the best rotation with every number of rules, for your character as it is. What that costs: [fewer rules](../research/fewer-rules.md).

## Why is it better?

A number like +12 DPS does not say why. This table does: it plays both characters for up to 200,000 fights each, with the same luck, and splits the difference by ability. It opens from

- *Why?* beside the difference your last change made, on the right of every tab,
- *Why?* beside each result of *Find the best*,
- *Compare* beside the breakdown, against another rotation, other talents or a character you saved.

One sentence names what gains and what loses most, and whether that is because it is used more often or hits harder. Below it every ability has its DPS on both sides, how often it is used and what one use does. Differences too small to be sure of are added up in one line, so the lines always add up to the total. Then follow uptimes, procs, wasted resources and stats, only those that differ. *Use the other* takes the other character over.

## How well do you play?

Flawless, good, average or sloppy, or each mistake by itself: slow reactions, dead time after a button, Shifting Power late, bleeds noticed late or refreshed too early, wrong buttons. Every result, *Find the best* included, is then for a player like that. Rogue and paladin have late cooldowns, Judgements and seals instead. *What mistakes cost* shows what to practise first. The levels are estimates, not measured from players; flawless is the default.

## Boss, type and biome

Some items are better against one kind of creature or in one kind of place: Hand of Justice gives three times as many extra attacks against dwarves, Heart of Wyrmthalak three times the damage against orcs, Cleansed Vilebranch Medallion 28 attack power more in forests. *Fight and buffs* has the bosses of Hyjal Summit, the Barrow Deeps and Onyxia's Lair, and choosing one sets three things, which can also be set by hand:

- **Type**: beast, demon, dragonkin, elemental, giant, humanoid, mechanical or undead.
- **Subtype**: one of 20 kinds, such as orc, dwarf, elf, plant, winged or aquatic.
- **Biomes**: forest and grassland, mountainous, snowy, desert, swamp, wasteland, haunted, cavernous, volcanic, stronghold or city. A room can be several, and those of the whole raid count in every room. Day, night and standing in water are extra, since they are not part of a boss.

The page says which of your items are stronger there, and every ranking counts it, the one for the addon too. With nothing set, none of these bonuses count. *Clear all* takes type, subtype and biomes away again.

The portraits are loaded from the picture server of Warcraft Logs; without them each boss shows its first letter. How we know what each boss is: [bosses](../research/bosses.md).

## Loot

Where you can get something better than what you wear. The buttons at the top switch the places on and off: each raid, dungeons, reputation, crafted items, quests, vendors, PvP and the world. Each button says how many better items there are, and how much the best one adds, before you switch it on. What is on stays on for your character.

- Every item you could get is tried on your character, with the enchant you wear in that slot: 128 fights each, 512 for what is not plainly worse, and 4,096 for what comes close to what you wear or is among the best for its slot. What is switched on goes first.
- The slots at the top limit the whole tab to one slot: with *Chest*, the buttons, the places and the list are only about chests. A slot with nothing better from what is switched on is dim.
- The items stand above their boss, dungeon, faction or profession, as high as the DPS they add. Below it stands how many of its items are better. Of dungeons, quest zones and so on, the 12 with the most to gain are shown.
- The list below has everything better than what you wear from what is switched on, the best first, and where each item is from. Click a place for its items only. *I have it* wears an item and keeps the old one on your list.
- Crafted items that only the crafter can wear say so. Reputation rewards, vendors and PvP gear of the other faction are left out.
- An item with random suffixes ("of the Tiger") counts with its best one.

Where items come from is from the data of wowsims/forever. Sonya Darkhallow's loot is in the Cache of the Warden there, Del'lynar Songwood's in Del'lynar's Effects. Items that it has no source for are missing here; *Find the best* tries them too.

## Raid

The best set for each of the 23 bosses from the items you own, with the swaps above each boss as high as the DPS they add.

It takes what you wear and the items on your list, and first finds the best set for a fight without type and biome, one swap after the other. It starts from what you wear and from every set bonus you could put together. From there it does the same for every boss, and takes back what is worth less than 1 DPS there. Items from the list are tried with the enchant you wear in that slot. On a ring or trinket a small picture shows which of your two it replaces.

*Copy for the addon* takes the sets into the game.

## New game data

wowsims/forever checks the game for hotfixes every hour and publishes its data on GitHub. This program looks there at every start and every three hours, fetches what changed and swaps it in: items, enchants, sets, consumables, tooltips, and the numbers of each class's abilities, talents and raid buffs. *Game data* at the top right shows when that happened and what changed, and has the switch for it.

- New data is tried before it is used. If a file cannot be read, a spell is gone, or the default cat suddenly does half or double, the old data stays and the panel says why.
- *Compare with wowsims* downloads the newest release of their command-line program and simulates your character and eleven others in both. On 27 December 2026 the largest difference was 0.12%.
- What an update cannot do is change how something works: a new talent, a new kind of effect, a reworked ability. The panel lists changes this program does not read, and the comparison shows whether they matter. Then the code has to follow. About 30 items have effects written by hand (`data/by_hand.json`); changes to those are listed the same way.

`feralsim convert <wowsims checkout>` makes the built-in data anew.
