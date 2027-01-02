//! What the result of a search must have: talents, items, enchants, and at least so much of a stat.
//!
//! Talents, items and enchants are hard rules: a character that breaks one is never simulated. A stat that falls short
//! costs DPS instead while the search climbs, because the way from one good character to the next often leads through one
//! that is a little short; at the end only those that have enough count.
use crate::data::db;
use crate::search::{fits, legal, show, trees, Build, Point, Pool, Space, ONE_HAND, plain, POINTS, USEFUL};
use crate::stats::{Gear, Setup, Sheet, Talents, NSLOT, SLOTS};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// What can be asked for: name, in words, and how much one point of it is worth beside the others.
pub fn stats() -> impl Iterator<Item = &'static (&'static str, &'static str, f64)> { crate::class::STATS.iter().chain(RESIST) }
pub const RESIST: &[(&str, &str, f64)] = &[("arcane", "Arcane Resistance", 1.0), ("fire", "Fire Resistance", 1.0), ("frost", "Frost Resistance", 1.0), ("nature", "Nature Resistance", 1.0), ("shadow", "Shadow Resistance", 1.0)];
fn stat(s: &Sheet, k: &str) -> f64 { RESIST.iter().position(|r| r.0 == k).map_or_else(|| crate::class::stat(s, k), |i| s.resist[i]) }
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Must {
    /// tree, talent, from and to how many points
    pub talents: Vec<(usize, usize, u8, u8)>,
    pub items: Vec<u32>,
    /// slot and enchant
    pub enchants: Vec<(usize, u32)>,
    /// name and the least of it: with all buffs, but resistances from items and enchants alone
    pub stats: Vec<(String, f64)>,
}
/// The rules of one search, and the character it starts from: the base setup, changed until it keeps the hard rules.
pub struct Rules { pub must: Must, pub from: Setup, price: AtomicU64 }
impl Rules {
    pub fn new(must: Must, from: Setup) -> Rules { let r = Rules { must, from, price: AtomicU64::new(0) }; r.set_price(1.5); r }
    pub fn price(&self) -> f64 { f64::from_bits(self.price.load(Relaxed)) }
    pub fn set_price(&self, p: f64) { self.price.store(p.to_bits(), Relaxed) }
    /// What a character that is short of something pays, in DPS.
    pub fn short(&self, s: &Sheet) -> f64 { self.price() * self.must.short(s) }
}
impl Must {
    pub fn is_empty(&self) -> bool { self.talents.is_empty() && self.items.is_empty() && self.enchants.is_empty() && self.stats.is_empty() }
    fn short(&self, s: &Sheet) -> f64 { self.stats.iter().map(|(k, min)| (min - stat(s, k) - 1e-6).max(0.0) * stats().find(|x| x.0 == k).map_or(1.0, |x| x.2)).sum() }
    pub fn talents_ok(&self, t: &str) -> bool { self.talents.is_empty() || self.build_ok(&Talents::parse(t).0) }
    fn build_ok(&self, b: &Build) -> bool { self.talents.iter().all(|&(t, k, lo, hi)| (lo..=hi).contains(&b[t][k])) }
    /// Does this character keep the hard rules?
    pub fn ok(&self, p: &Point) -> bool {
        self.items.iter().all(|id| p.gear.iter().any(|g| g.id == *id)) && self.enchants.iter().all(|&(k, e)| p.gear[k].ench == e) && self.talents_ok(&p.tal)
    }
    /// Refuses rules that make no sense.
    pub fn check(&self) -> Result<(), String> {
        for &(t, k, lo, hi) in &self.talents { let x = trees().get(t).and_then(|x| x.t.get(k)).ok_or("no such talent")?; if lo as u32 > x.m || lo > hi { return Err(format!("{} cannot have {lo} points", x.n)) } }
        for &(k, e) in &self.enchants { if k >= NSLOT || db().enchant(e, crate::search::slot_name(k)).is_none() { return Err(format!("no such enchant for {}", SLOTS.get(k).unwrap_or(&"that slot"))) } }
        for (k, _) in &self.stats { if !stats().any(|x| x.0 == k) { return Err(format!("no such stat: {k}")) } }
        Ok(())
    }
    /// The rules a character does not keep, in words.
    pub fn missing(&self, p: &Point, s: &Sheet) -> Vec<String> {
        let (d, b) = (db(), Talents::parse(&p.tal).0);
        let mut o = vec![];
        for &(t, k, lo, hi) in &self.talents { let x = &trees()[t].t[k]; let n = b[t][k]; if n < lo { o.push(format!("{} at {lo} of {} (it has {n})", x.n, x.m)) } else if n > hi { o.push(if hi == 0 { format!("no {}", x.n) } else { format!("{} at {hi} at most", x.n) }) } }
        for id in &self.items { if !p.gear.iter().any(|g| g.id == *id) { o.push(d.item(*id).map_or(id.to_string(), |i| i.n.clone())) } }
        for &(k, e) in &self.enchants { if p.gear[k].ench != e { if let Some(e) = d.enchant(e, crate::search::slot_name(k)) { o.push(e.n.clone()) } } }
        for (k, min) in &self.stats { let have = stat(s, k); if have < min - 1e-6 { let n = stats().find(|x| x.0 == k).map_or("", |x| x.1); o.push(format!("{min}{}{n} (it has {})", if n.starts_with('%') { "" } else { " " }, (have * 100.0).round() / 100.0)) } }
        o
    }

    /// Rings and trinkets change places inside a search, so one that is kept is asked for by name instead.
    pub fn keep(&mut self, pool: &mut Pool, base: &Setup) {
        for k in [10, 12] {
            let v: Vec<usize> = [k, k + 1].into_iter().filter(|j| pool.fixed.contains(j)).collect();
            if v.len() != 1 { continue }
            let id = base.gear.get(v[0]).map_or(0, |g| g.id);
            if id == 0 { continue }
            pool.fixed.retain(|j| *j != v[0]);
            if !self.items.contains(&id) { self.items.push(id) }
        }
    }
    /// Puts the items and enchants into the options, and into the character the search starts from.
    pub fn gear(&self, sp: &mut Space, pool: &Pool, from: &mut Setup) -> Result<(), String> {
        let d = db();
        from.gear.resize(NSLOT, Gear::default());
        let two = |id: u32| d.item(id).map_or(false, |i| i.hand.as_deref() == Some("2h"));
        let mut taken: Vec<(usize, u32)> = vec![];
        // what goes in one hand only comes first
        let mut items = self.items.clone();
        if crate::class::DUAL { items.sort_by_key(|id| d.item(*id).map_or(true, |i| i.hand.as_deref() == Some("1h"))) }
        for id in items {
            let i = d.item(id).ok_or_else(|| format!("item {id} is not in the database"))?;
            let k = (0..NSLOT).find(|&k| fits(i, k)).ok_or_else(|| format!("{} does not go in any slot", i.n))?;
            let (pair, sfx) = (matches!(k, 10 | 12) || k == 14 && fits(i, 15), if i.sfx.is_empty() { vec![0] } else { i.sfx.iter().map(|x| x.0).collect() });
            if taken.iter().filter(|t| t.0 == k).count() > pair as usize { return Err(format!("{} has no place beside the other {} you ask for", i.n, if pair { "two" } else { "item" })) }
            taken.push((k, id));
            let worn = from.gear.iter().any(|g| g.id == id);
            // comparing picked items leaves every slot out of the pool; keeping some of them is what the user asked for
            let kept = |j: usize| pool.fixed.len() < NSLOT && pool.fixed.contains(&j);
            if !worn && kept(k) && (!pair || kept(k + 1)) { return Err(format!("{} has no place: you keep what you wear there", i.n)) }
            if pair {
                // it can go in either place; the options of both stay
                for j in [k, k + 1] { if sp.slots[j].is_empty() { if worn { continue } sp.slots[j].push(from.gear[j]) } for &s in &sfx { let g = Gear { id, ench: if plain(j) { 0 } else { from.gear[j].ench }, sfx: s }; if !sp.slots[j].contains(&g) { sp.slots[j].push(g) } } }
                if !worn { let j = [k, k + 1].into_iter().find(|&j| !self.items.contains(&from.gear[j].id)).unwrap(); from.gear[j] = Gear { id, ench: if plain(j) { 0 } else { from.gear[j].ench }, sfx: sfx[0] } }
                continue;
            }
            let was = from.gear[k];
            sp.slots[k].retain(|g| g.id == id);
            if sp.slots[k].is_empty() { for &s in &sfx { if worn && s != was.sfx { continue } sp.slots[k].push(Gear { id, sfx: s, ench: if plain(k) { 0 } else if k == 14 && !two(id) && d.enchant(was.ench, "weapon").map_or(false, |e| e.two != 0) { ONE_HAND } else { was.ench } }) } }
            if pool.enchants { let mut one = Space::default(); one.slots[k] = sp.slots[k].clone(); pool.add_enchants(&mut one, from); sp.slots[k] = one.slots[k].clone() }
            if !worn { from.gear[k] = sp.slots[k][0] }
            if k == 14 && two(id) { from.gear[15] = Gear::default(); sp.slots[15] = vec![] }
            if k == 15 && two(from.gear[14].id) {
                sp.slots[14].retain(|g| !two(g.id));
                from.gear[14] = *sp.slots[14].iter().max_by(|a, b| { let v = |g: &Gear| d.item(g.id).map_or(0.0, |i| i.dps); v(a).total_cmp(&v(b)) }).ok_or_else(|| format!("{} needs a one-hander beside it", i.n))?;
            }
        }
        if taken.iter().any(|t| t.0 == 14 && two(t.1)) && taken.iter().any(|t| t.0 == 15) { return Err("a two-hander leaves no room for an off hand".into()) }
        for &(k, e) in &self.enchants {
            let only_two = k == 14 && d.enchant(e, "weapon").map_or(false, |x| x.two != 0);
            let old = if sp.slots[k].is_empty() { vec![from.gear[k]] } else { std::mem::take(&mut sp.slots[k]) };
            for g in old { let g = Gear { ench: e, ..g }; if g.id != 0 && !(only_two && !two(g.id)) && !sp.slots[k].contains(&g) { sp.slots[k].push(g) } }
            let first = *sp.slots[k].first().ok_or_else(|| format!("nothing for {} can take that enchant", SLOTS[k]))?;
            let g = Gear { ench: e, ..from.gear[k] };
            from.gear[k] = if sp.slots[k].contains(&g) { g } else { first };
            if k == 14 && two(from.gear[14].id) { from.gear[15] = Gear::default() }
        }
        Ok(())
    }
    /// Learnable builds as close to this one as the rules allow. Many, if points have to be given up somewhere: which ones
    /// cost least is for the simulator to say.
    pub fn builds(&self, s: &str) -> Result<Vec<String>, String> {
        let mut b = Talents::parse(s).0;
        if self.build_ok(&b) { return Ok(vec![s.to_string()]) }
        let tr = trees();
        let least = |t: usize, k: usize| self.talents.iter().find(|x| (x.0, x.1) == (t, k)).map_or(0, |x| x.2);
        let most = |t: usize, k: usize| self.talents.iter().find(|x| (x.0, x.1) == (t, k)).map_or(tr[t].t[k].m as u8, |x| x.3);
        for &(t, k, lo, hi) in &self.talents { b[t][k] = b[t][k].clamp(lo, hi) }
        // what hangs on a talent that had to go, goes too, unless it is asked for
        for t in 0..3 { for k in 0..tr[t].t.len() { let x = &tr[t].t[k]; if let Some(p) = x.p { if b[t][k] > 0 && (b[t][p] as u32) < tr[t].t[p].m { if least(t, k) == 0 { b[t][k] = 0 } else { b[t][p] = tr[t].t[p].m as u8 } } } } }
        // the rows above need their points: useful talents first
        for t in 0..3 { for r in 1..=6 {
            if !(0..tr[t].t.len()).any(|k| tr[t].t[k].r >= r && b[t][k] > 0) { continue }
            loop {
                let above: u32 = (0..tr[t].t.len()).filter(|&k| tr[t].t[k].r < r).map(|k| b[t][k] as u32).sum();
                if above >= 5 * r { break }
                let open = |k: &usize| { let x = &tr[t].t[*k]; x.r < r && b[t][*k] < most(t, *k) && x.p.map_or(true, |p| b[t][p] as u32 >= tr[t].t[p].m) };
                let Some(k) = (0..tr[t].t.len()).filter(open).min_by_key(|k| (!USEFUL[t].contains(k), tr[t].t[*k].r)) else { return Err("the talents you ask for cannot be learned together".into()) };
                b[t][k] += 1;
            }
        } }
        let spent = |b: &Build| b.iter().flatten().map(|x| *x as u32).sum::<u32>();
        // too many points: take them away one by one, in every way, keeping those that lose the fewest useful ones
        let mut all = vec![b];
        while all.first().map_or(false, |b| spent(b) > POINTS) {
            let mut seen: HashSet<Build> = HashSet::new();
            let mut next: Vec<(u32, Build)> = vec![];
            for b in &all { for t in 0..3 { for k in 0..tr[t].t.len() {
                if b[t][k] <= least(t, k) { continue }
                let mut c = *b; c[t][k] -= 1;
                if holds(&c) && seen.insert(c) { next.push(((0..3).map(|t| USEFUL[t].iter().map(|&k| c[t][k] as u32).sum::<u32>()).sum(), c)) }
            } } }
            next.sort_by(|a, b| b.0.cmp(&a.0));
            next.truncate(400);
            all = next.into_iter().map(|x| x.1).collect();
        }
        all.retain(|b| legal(b) && self.build_ok(b));
        if all.is_empty() { return Err(format!("the talents you ask for cannot be learned together with {POINTS} points")) }
        Ok(all.iter().map(show).collect())
    }
}
/// Learnable, but for the number of points.
fn holds(b: &Build) -> bool {
    trees().iter().enumerate().all(|(t, tr)| tr.t.iter().enumerate().all(|(k, x)| b[t][k] == 0 || {
        let above: u32 = tr.t.iter().zip(&b[t]).filter(|(y, _)| y.r < x.r).map(|(_, c)| *c as u32).sum();
        above >= 5 * x.r && x.p.map_or(true, |p| b[t][p] as u32 >= tr.t[p].m)
    }))
}
