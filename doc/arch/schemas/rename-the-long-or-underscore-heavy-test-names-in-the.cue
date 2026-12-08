// DDD role: ValueObject

package schemas

// #TestNameSite is one flagged test name and its decision.
// DDD role: ValueObject
#TestNameSite: {
    module: string & !=""
    name:   string & !=""
    cited:  bool
    action: "rename" | "residual"
    reason: string & !=""
}

// #TestNameCensus is the measured adapter list.
// DDD role: ValueObject
#TestNameCensus: [...#TestNameSite]
