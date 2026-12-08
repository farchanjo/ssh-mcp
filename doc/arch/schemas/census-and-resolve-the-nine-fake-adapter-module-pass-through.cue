// DDD role: ValueObject

package schemas

// #FakeSite is one censused fake-adapter finding and its outcome.
// DDD role: ValueObject
#FakeSite: {
    file:    string
    method:  string
    outcome: "consolidate" | "residual"
    reason:  string
}

// #FakeCensus is the measured list; a site not listed is not a finding.
// DDD role: ValueObject
#FakeCensus: [...#FakeSite]
