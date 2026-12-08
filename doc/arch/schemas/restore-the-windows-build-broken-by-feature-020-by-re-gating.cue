// DDD role: ValueObject

package schemas

// #CfgSite is one gate that must move and its platform direction.
// DDD role: ValueObject
#CfgSite: {
    file:   string & !=""
    line:   int & >0
    action: "gate" | "ungate"
}

// #CfgPlan is the measured nine-site list.
// DDD role: ValueObject
#CfgPlan: [...#CfgSite]
