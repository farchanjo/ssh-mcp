// DDD role: ValueObject

package schemas

// #SessionsArg is one new opt-in argument and its default.
// DDD role: ValueObject
#SessionsArg: {
    name:    "summary" | "probe"
    default: bool
    effect:  string & !=""
}

// #SessionsPlan is the two-argument plan.
// DDD role: ValueObject
#SessionsPlan: [...#SessionsArg]
