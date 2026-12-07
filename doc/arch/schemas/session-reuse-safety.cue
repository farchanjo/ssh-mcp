// DDD role: ValueObject

package schemas

// #ConnectIdentity is the single-flight key: the pair `Auto` reuse already
// compares. `agent_id` ranks matches but does not key the flight.
// DDD role: ValueObject
#ConnectIdentity: {
	host:     string & !=""
	port:     uint16
	username: string & !=""
}

// #FlightState is the two outcomes a caller can obtain for one identity.
// DDD role: ValueObject
#FlightState: "leader" | "follower"

// #FlightOutcome is what a follower observes: the leader's session or the
// leader's error. Exactly one branch is populated.
// DDD role: ValueObject
#FlightOutcome: {
	state: #FlightState
	session_id?: string
	error_code?: string
}

// #ProbeBound is the wall-clock ceiling of one health probe and the reason a
// timeout is a probe failure, not a transport failure.
// DDD role: ValueObject
#ProbeBound: {
	timeout_source: "src/adapters/ssh/russh_adapter.rs:125-145"
	on_expiry:      "unhealthy"
	purge_path:     "src/application/connect_session.rs:260-267"
}

// #RunDisconnect is the `ssh_run` disconnect rule.
// DDD role: ValueObject
#RunDisconnect: {
	connect_outcome: "created" | "reused"
	disconnect_after: bool
	disconnects: bool
	rendered_false_when_reused: true
}

// #WireSurface is the frozen part of the `ssh_run` response.
// DDD role: ValueObject
#WireSurface: {
	disconnected_line: "DISCONNECTED: <bool>"
	structured_key:    "disconnected"
	types_fixed:       true
}
