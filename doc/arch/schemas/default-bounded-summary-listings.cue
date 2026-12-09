// DDD role: ValueObject

package schemas

// #HealthCounts is the closed health grouping of a session summary.
// DDD role: ValueObject
#HealthCounts: {
    healthy:   uint & >=0
    unhealthy: uint & >=0
    unknown:   uint & >=0
}

// #StatusCounts is the closed status grouping of a command summary.
// DDD role: ValueObject
#StatusCounts: {
    running:   uint & >=0
    completed: uint & >=0
    cancelled: uint & >=0
    failed:    uint & >=0
}

// #StateCounts is the closed lane-state grouping of a subscription summary.
// DDD role: ValueObject
#StateCounts: {
    active: uint & >=0
    paused: uint & >=0
}

// #SchemeCounts is the closed resource-scheme grouping of a subscription
// summary.
// DDD role: ValueObject
#SchemeCounts: {
    shell:    uint & >=0
    command:  uint & >=0
    transfer: uint & >=0
    session:  uint & >=0
    forward:  uint & >=0
    serial:   uint & >=0
    rsync:    uint & >=0
}

// #DeviceCounts is the closed device-family grouping of a serial scan. A
// /dev/tty.* dial-in name (macOS) is the twin of /dev/cu.* and counts as cu.
// DDD role: ValueObject
#DeviceCounts: ["ttyUSB" | "ttyACM" | "ttyS" | "cu" | "COM" | "other"]: uint & >=0

// #SessionSummary is the ssh_sessions default reply payload.
// DDD role: ValueObject
#SessionSummary: {
    total:     uint & >=0
    by_agent:  [string]: uint & >=0
    by_host:   [string]: uint & >=0
    by_health: #HealthCounts
}

// #CommandSummary is the ssh_commands default reply payload.
// DDD role: ValueObject
#CommandSummary: {
    total:     uint & >=0
    by_status: #StatusCounts
}

// #SubscriptionSummary is the sub_list default reply payload.
// DDD role: ValueObject
#SubscriptionSummary: {
    total:     uint & >=0
    by_scheme: #SchemeCounts
    by_state:  #StateCounts
}

// #SerialActiveSummary is the serial_active default reply payload.
// DDD role: ValueObject
#SerialActiveSummary: {
    total:    uint & >=0
    by_baud:  [string]: uint & >=0
    by_label: [string]: uint & >=0
}

// #SerialScanSummary is the serial_scan default reply payload.
// DDD role: ValueObject
#SerialScanSummary: {
    total:     uint & >=0
    by_device: #DeviceCounts
}
