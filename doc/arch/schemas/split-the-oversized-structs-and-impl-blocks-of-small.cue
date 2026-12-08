// DDD role: ValueObject

package schemas

// #EntitySite is one small-entities finding and its decision.
// DDD role: ValueObject
#EntitySite: {
    file:   string & !=""
    kind:   "struct-fields" | "struct-block" | "impl-block"
    action: "extract" | "split" | "residual"
    reason: string & !=""
}

// #EntityCensus is the measured 175-site list.
// DDD role: ValueObject
#EntityCensus: [...#EntitySite]
