// DDD role: ValueObject

package schemas

// #NameSite is one getter-setter or nesting site and its decision.
// DDD role: ValueObject
#NameSite: {
    rule:   "getter-setter" | "nesting-depth"
    file:   string & !=""
    item:   string & !=""
    action: "rename" | "flatten" | "residual"
    reason: string & !=""
}

// #NameCensus is the measured 53-site list.
// DDD role: ValueObject
#NameCensus: [...#NameSite]
