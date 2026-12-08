// DDD role: ValueObject

package schemas

// #TypeSite is one file with a second top-level type and its decision.
// DDD role: ValueObject
#TypeSite: {
    file:    string & !=""
    types:   [...string]
    action:  "move" | "residual"
    reason:  string & !=""
}

// #TypeCensus is the measured 50-file list.
// DDD role: ValueObject
#TypeCensus: [...#TypeSite]
