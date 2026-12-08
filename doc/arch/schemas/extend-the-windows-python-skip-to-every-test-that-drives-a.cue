// DDD role: ValueObject

package schemas

// #SkipCoverage is the Windows skip coverage and its form.
// DDD role: ValueObject
#SkipCoverage: {
    form:   "fixture-closure" | "explicit-marker"
    covers: [...string]
    reason: string & !=""
}

// #SkipPlan is the measured plan.
// DDD role: ValueObject
#SkipPlan: [...#SkipCoverage]
