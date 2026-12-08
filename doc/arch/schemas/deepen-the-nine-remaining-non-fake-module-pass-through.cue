// DDD role: ValueObject

package schemas

// #CensusSite is one finding the census confirms, with the deepening that
// replaces the forward.
// DDD role: ValueObject
#CensusSite: {
    file:   string
    method: string
    fix:    "terminate" | "bool" | "inline" | "add_zero" | "trait_only"
}

// #Census is the measured site list; a site not listed is an accepted
// residual.
// DDD role: ValueObject
#Census: [...#CensusSite]
