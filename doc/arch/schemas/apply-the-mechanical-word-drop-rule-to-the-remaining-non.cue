// DDD role: ValueObject

package schemas

// #MechSite is one flagged non-adapter test name and its decision.
// DDD role: ValueObject
#MechSite: {
    module: string & !=""
    name:   string & !=""
    cited:  bool
    action: "rename" | "residual"
    reason: string & !=""
}

// #MechCensus is the measured non-adapter list.
// DDD role: ValueObject
#MechCensus: [...#MechSite]
