// DDD role: ValueObject

package schemas

// #ForwardSite is one method removed by the feature and the shape that
// replaces it: a field read, or one method carrying the decision.
// DDD role: ValueObject
#ForwardSite: {
    type:   "RsyncSession" | "SessionEntity" | "FlightLeader"
    method: string
    fix:    "field" | "plan_totals" | "record" | "health_probe" | "publish"
}

// #ForwardPlan is the accepted plan: eleven sites, no suppression.
// DDD role: ValueObject
#ForwardPlan: [...#ForwardSite]
