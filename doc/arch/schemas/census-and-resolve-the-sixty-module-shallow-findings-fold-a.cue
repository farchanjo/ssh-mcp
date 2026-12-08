// DDD role: ValueObject

package schemas

// #ShallowSite is one censused module and its decision.
// DDD role: ValueObject
#ShallowSite: {
    module:   string & !=""
    decision: "fold" | "residual"
    reason:   string & !=""
    caller?:  string
}

// #ShallowCensus is the measured list; 60 sites, 6 folds, 54 residuals.
// DDD role: ValueObject
#ShallowCensus: [...#ShallowSite]
