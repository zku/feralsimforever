package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"strconv"
	"time"

	"github.com/wowsims/forever/sim/common"
	"github.com/wowsims/forever/sim/core"
	"github.com/wowsims/forever/sim/core/proto"
	"github.com/wowsims/forever/sim/druid/feralcat"
	"google.golang.org/protobuf/encoding/protojson"
)

type act struct {
	Id     string  `json:"id"`
	Casts  float64 `json:"casts"`
	Hits   float64 `json:"hits"`
	Crits  float64 `json:"crits"`
	Miss   float64 `json:"miss"`
	Dodge  float64 `json:"dodge"`
	Glance float64 `json:"glance"`
	Ticks  float64 `json:"ticks"`
	CTicks float64 `json:"cticks"`
	Dps    float64 `json:"dps"`
}

func base() *proto.RaidSimRequest {
	p := &proto.Player{
		Class: proto.Class_ClassDruid, Race: proto.Race_RaceTauren,
		TalentsString: "050021-53200032123012125001-055",
		Equipment:     core.GetGearSet("ui/specs/druid/feralcat/gear_sets", "cat").GearSet,
		Consumables:   &proto.ConsumesSpec{},
		Buffs:         &proto.IndividualBuffs{GreaterBlessingOfKings: true, GreaterBlessingOfMight: 1},
		Spec:          &proto.Player_FeralCatDruid{FeralCatDruid: &proto.FeralCatDruid{Options: &proto.FeralCatDruid_Options{AssumeBleedActive: true}}},
		Rotation:      core.GetAplRotation("ui/specs/druid/feralcat/apls", "adaptive").Rotation,
		Profession1:   proto.Profession_Engineering, Profession2: proto.Profession_Enchanting,
		ReactionTimeMs: 150, ReactionTimeMaxMs: 350, DistanceFromTarget: 5,
	}
	rb := &proto.RaidBuffs{ArcaneIntellect: true, PrayerOfSpirit: true, MarkOfTheWild: true, PowerWordFortitude: true, StrengthOfEarthTotem: 1, GraceOfAirTotem: 1, WindfuryTotem: true, BattleShout: 1}
	pb := &proto.PartyBuffs{ManaSpringTotem: proto.TristateEffect_TristateEffectRegular}
	db := &proto.Debuffs{JudgementOfWisdom: true, SunderArmor: true, GiftOfArthas: true}
	return &proto.RaidSimRequest{
		Raid:       core.SinglePlayerRaidProto(p, pb, rb, db),
		Encounter:  &proto.Encounter{Duration: 180, DurationVariation: 5, Targets: []*proto.Target{core.NewDefaultTarget()}},
		SimOptions: &proto.SimOptions{Iterations: 1000, RandomSeed: 1},
	}
}

func main() {
	feralcat.RegisterFeralCatDruid()
	common.RegisterAllEffects()
	switch os.Args[1] {
	case "default":
		b, _ := protojson.MarshalOptions{Multiline: true, UseProtoNames: true}.Marshal(base())
		fmt.Println(string(b))
	case "bench":
		n, _ := strconv.Atoi(os.Args[2])
		r := base()
		r.SimOptions.Iterations = int32(n)
		t := time.Now()
		var res *proto.RaidSimResult
		if len(os.Args) > 3 {
			res = core.RunRaidSimConcurrent(r)
		} else {
			res = core.RunRaidSim(r)
		}
		el := time.Since(t)
		if res.Error != nil {
			panic(res.Error.Message)
		}
		fmt.Printf("iters=%d time=%v iter/s=%.0f dps=%.2f\n", n, el, float64(n)/el.Seconds(), res.RaidMetrics.Dps.Avg)
	case "serve":
		sc := bufio.NewScanner(os.Stdin)
		sc.Buffer(make([]byte, 1<<20), 1<<26)
		w := bufio.NewWriter(os.Stdout)
		for sc.Scan() {
			var in struct {
				Cmd string          `json:"cmd"`
				Req json.RawMessage `json:"req"`
			}
			if err := json.Unmarshal(sc.Bytes(), &in); err != nil {
				panic(err)
			}
			r := &proto.RaidSimRequest{}
			if err := protojson.Unmarshal(in.Req, r); err != nil {
				panic(err)
			}
			out := map[string]any{}
			func() {
				defer func() {
					if e := recover(); e != nil {
						out["error"] = fmt.Sprint(e)
					}
				}()
				if in.Cmd == "stats" {
					cs := core.ComputeStats(&proto.ComputeStatsRequest{Raid: r.Raid, Encounter: r.Encounter})
					if cs.ErrorResult != "" {
						out["error"] = cs.ErrorResult
						return
					}
					ps := cs.RaidStats.Parties[0].Players[0]
					out["gear"] = ps.GearStats.Stats
					out["base"] = ps.BaseStats.Stats
					out["buffs"] = ps.BuffsStats.Stats
					out["final"] = ps.FinalStats.Stats
					out["pseudo"] = ps.FinalStats.PseudoStats
					out["sets"] = ps.Sets
					return
				}
				res := core.RunRaidSim(r)
				if res.Error != nil {
					out["error"] = res.Error.Message
					return
				}
				p := res.RaidMetrics.Parties[0].Players[0]
				n := float64(res.IterationsDone)
				out["dps"] = p.Dps.Avg
				out["stdev"] = p.Dps.Stdev
				out["n"] = n
				out["dur"] = res.AvgIterationDuration
				out["logs"] = res.Logs
				acts := []act{}
				for _, a := range p.Actions {
					x := act{Id: a.Id.String()}
					for _, t := range a.Targets {
						x.Casts += float64(t.Casts) / n
						x.Hits += float64(t.Hits) / n
						x.Crits += float64(t.Crits) / n
						x.Miss += float64(t.Misses) / n
						x.Dodge += float64(t.Dodges) / n
						x.Glance += float64(t.Glances) / n
						x.Ticks += float64(t.Ticks) / n
						x.CTicks += float64(t.CritTicks) / n
						x.Dps += t.Damage / n / res.AvgIterationDuration
					}
					acts = append(acts, x)
				}
				out["actions"] = acts
				resrc := []map[string]any{}
				for _, m := range p.Resources {
					resrc = append(resrc, map[string]any{"id": m.Id.String(), "type": m.Type.String(), "ev": float64(m.Events) / n, "gain": m.Gain / n, "actual": m.ActualGain / n})
				}
				out["resources"] = resrc
				au := []map[string]any{}
				for _, a := range p.Auras {
					au = append(au, map[string]any{"id": a.Id.String(), "up": a.UptimeSecondsAvg, "procs": a.ProcsAvg})
				}
				out["auras"] = au
			}()
			b, err := json.Marshal(out)
			if err != nil {
				panic(err)
			}
			w.Write(b)
			w.WriteByte('\n')
			w.Flush()
		}
	}
}
