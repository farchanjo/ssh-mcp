// DDD role: ValueObject

package schemas

// #ElseSite is one no-else finding and its decision.
// DDD role: ValueObject
#ElseSite: {
    area:   string & !=""
    file:   string & !=""
    line:   int & >0
    action: "flatten" | "residual"
    form:   "early-return" | "guard" | "let-else" | "match" | "none"
    reason: string & !=""
}

// #ElseCensus is the measured 85-site list.
// DDD role: ValueObject
#ElseCensus: [...#ElseSite]
