// DDD role: ValueObject

package schemas

// #ModulePurposes names the four modules and the general mechanism each one
// keeps; every specific purpose moves to its own file named after it.
// DDD role: ValueObject
#ModulePurposes: {
    "src/adapters/lifecycle/leak_watcher.rs": "watcher, config, handle, scan loop, classify"
    "src/adapters/notifier/rmcp_peer.rs":      "peer table"
    "src/adapters/ssh/internal/client.rs":     "address, config, connect, auth, retry"
    "src/application/subscription_admin.rs":   "module root"
}

// #MovedPurpose is one specific purpose and its destination file.
// DDD role: ValueObject
#MovedPurpose: {
    source:      string
    destination: string
    items:       [...string]
}

// #SplitPlan is the accepted plan: the general file keeps its name, the
// specific purpose moves.
// DDD role: ValueObject
#SplitPlan: [...#MovedPurpose]
