// DDD role: ValueObject

package schemas

// #SkipRule is the Windows skip condition and its fixture set.
// DDD role: ValueObject
#SkipRule: {
    platform: "win32"
    env:      "SSH_MCP_TEST_TARGET"
    fixtures: [...string]
    reason:   string & !=""
}

// #SubsetPlan is the measured plan: one rule, two fixtures.
// DDD role: ValueObject
#SubsetPlan: [...#SkipRule]
