# The addon

`addon/FeralSim` shows on every item in the game how much DPS it would add for you, and where it ranks: in your bags, on the boss, in a loot roll, or behind a link in the chat.

```
feralsim                     +6.2 DPS
2nd of 175            yours is 9th
```

1. Put the folder `FeralSim` into `Interface/AddOns` of the game, from here or from [FeralSim.zip](https://zku.github.io/feralsimforever/FeralSim.zip). `/feralsim` or the button under the character window opens it.
2. *Export* gives your gear, enchants, random suffixes and talents as text. Paste it into *Import* on the web page.
3. Look over rotation, buffs and fight there, then press *Export* and *Rank every item*. It tries every item of Phase 1 from item level 50 in every slot, with the enchant you have there: 256 fights each, 1,024 for the 40 best of a slot and what you wear, and 4,096 for the 14 best. A number far down the list can be off by about half a DPS, the leaders by 0.2.
4. *Import* in the addon takes the text, 45 to 65 kB.

The window has the ranked list of every slot, with where each item comes from, a search by item, boss or place, and a switch that leaves out the rewards of the PvP ranks.

**For each boss**: *Bosses* in the window has the sets from the tab *Raid* of the web page. When you target a boss outside of combat and have something better for him in your bags, a small window says what, and puts it on with a click. *Not now* keeps it quiet about that boss until you log in again. *Export* has what is in your bags, not in the bank, and *Import* on the web page offers to put it on your list.

- The addon simulates nothing, it only sorts. It always compares with what you wear at the moment. When that is no longer what you exported, the numbers are "about" right: a new item mostly shifts the others by less than 1 DPS, but breaking a set or losing hit can shift some by 6 to 20. The window says how many items have changed; export again when you can.
- Rings and trinkets are one list, compared with the weaker of your two. A one-hander of a rogue has a line for each hand.
- Random suffixes that are never the best choice are not tried. Such an item says "at most", which is the number of its best suffix.
- The last rankings you imported are kept for each character, until you import others.
- It uses the font Expressway if one of your addons provides it, else the narrow font of the game.
- The way to read talents comes from the WowSims Exporter (MIT licence).

`lua5.1 addon/test.lua <rankings>` and `lua5.1 addon/test_raid.lua <sets>` run the addon outside of the game with texts from the web page; `addon/wow.lua` stands in for the game.
