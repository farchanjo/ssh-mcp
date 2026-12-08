// DDD role: ValueObject

package schemas

// #CiStep is one workflow step and its platform gate.
// DDD role: ValueObject
#CiStep: {
    job:     string & !=""
    command: string & !=""
    gate:    "runner.os == 'Windows'"
}

// #CiPlan is the measured step list.
// DDD role: ValueObject
#CiPlan: [...#CiStep]
