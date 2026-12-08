// DDD role: ValueObject

package schemas

// #NameSite is one censused production name and its decision.
// DDD role: ValueObject
#NameSite: {
    item:   string & !=""
    kind:   "binding" | "function" | "type" | "field"
    wire:   bool
    action: "rename" | "split" | "residual"
    reason: string & !=""
}

// #NameCensus is the measured production list.
// DDD role: ValueObject
#NameCensus: [...#NameSite]
