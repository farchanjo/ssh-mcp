// DDD role: ValueObject

package schemas

// #DebouncerPacing is FR-001 to FR-004: the four wakeup kinds, the shared
// dirty flag and which arm may broadcast an empty window. Every line was read
// from the worktree of commit 5f10e3c.
// DDD role: ValueObject
#DebouncerPacing: {
	loop: {
		file:   "src/adapters/subscription/memory_registry.rs"
		task:   "src/adapters/subscription/memory_registry.rs:1001"
		select: "src/adapters/subscription/memory_registry.rs:1022-1040"
		biased: true
	}
	state: {
		value:   "FlushState { bytes: AtomicUsize, dirty: AtomicBool }"
		map:     "bytes_since_flush"
		set_by:  ["poke (Release)", "record_bytes (Release, before the threshold-0 return)"]
		clear:   "dirty.swap(false, AcqRel) and bytes.swap(0) together in broadcast_and_reset"
		deliver: "dirty || bytes > 0"
	}
	arms: {
		flush_now: {
			site:      "src/adapters/subscription/memory_registry.rs:1024-1029"
			cooldown:  "SSH_NOTIFY_FLUSH_NOW_MIN_MS"
			default:   10
			clamp:     [0, 1_000]
			empty:     "silent when the snapshot reports no pending work"
		}
		waker: {
			site:  "src/adapters/subscription/memory_registry.rs:1030-1033"
			empty: "silent when the snapshot reports no pending work; a genuine zero-byte poke still delivers"
		}
		force_flush: {
			site:    "src/adapters/subscription/memory_registry.rs:1034-1036"
			env:     "SSH_NOTIFY_FORCE_FLUSH_MS"
			default: 5_000
			clamp:   [100, 60_000]
			empty:   "silent when the snapshot reports no pending work"
		}
		keepalive: {
			site:    "src/adapters/subscription/memory_registry.rs:1037-1039"
			env:     "SSH_NOTIFY_KEEPALIVE_S"
			default: 30
			clamp:   [5, 300]
			empty:   "the only arm allowed to broadcast empty; also clears the flag"
		}
	}
	zero_threshold: "record_bytes still sets dirty and counts; the threshold notify and the cooldown are skipped"
	legacy_twin: "src/adapters/subscription/legacy.rs:561-598"
	duplicate_rule: "one notification per pending window, whichever arm wakes first; a stale permit is silent"
}

// #Lifetime is FR-010: the three lifetime variants and the activity that
// resets the grace window. The value is inert today.
// DDD role: ValueObject
#Lifetime: {
	value:        "src/domain/subscription.rs:166-182"
	stored_at:    "src/adapters/subscription/subscriber_lane.rs:156"
	readers_now:  ["src/adapters/subscription/subscriber_lane.rs:246", "src/adapters/subscription/subscriber_lane.rs:298"]
	variants: {
		manual:     "never auto-closes"
		auto_close: {field: "grace_ms", default_ms: 2_000, activity: ["delivery", "read_cursor_advance"]}
		lease:      {field: "ttl_secs", default_s: 60, activity: "none"}
	}
	expiry: "close through the normal close path; a later sub_close answers SUB_NOT_FOUND"
}

// #TerminalPaths is FR-005 to FR-009 and FR-019: each path and the operation
// it must run. The operation is flush, close, drop, stop, remove.
// DDD role: ValueObject
#TerminalPaths: {
	operation: {
		order: ["final broadcast when dirty or bytes > 0", "close lanes", "drop peers", "stop debouncer", "remove per-resource maps"]
		idempotent: true
	}
	paths: {
		command_completed: "src/adapters/ssh/internal/client.rs:757-764"
		command_failed:    ["src/adapters/ssh/internal/client.rs:659-663", "src/adapters/ssh/internal/client.rs:720-731"]
		command_cancelled: "src/adapters/ssh/internal/client.rs:781-803"
		command_timeout:   "src/adapters/ssh/internal/client.rs:806-817"
		shell_close:       "src/adapters/ssh/russh_adapter.rs:784-818"
		remote_eof:        "src/adapters/ssh/russh_adapter.rs:1498-1527"
		transfer_terminal: "src/adapters/sftp/internal/sftp.rs:780-854"
		serial_close:      "src/adapters/serial/state.rs:399-406"
		serial_eof:        "src/adapters/serial/state.rs:573-629"
		rsync_terminal:    "src/application/rsync_sync.rs:795-813"
		session_disconnect: "src/application/disconnect_session.rs:202-222"
		agent_disconnect:   "src/application/disconnect_agent.rs:200-221"
		forward_close:      "src/adapters/ssh/russh_adapter.rs:890-897"
	}
	health_lane: "session://<id>/health closes in both cascades"
	maps_removed: ["debounce_tasks", "wakers", "flush_now", "bytes_since_flush (bytes + dirty)", "sequence_counters", "event_tails", "peer_progress", "sub_progress"]
	consumer_stop: "release_if_idle_uri keeps sequence_counters and event_tails; only resource_end removes them"
}

// #ReadCap is FR-014 to FR-016: the bounded read, the cursor rule and the
// compensation forwarding.
// DDD role: ValueObject
#ReadCap: {
	knob: {
		env:     "SSH_RESOURCE_READ_MAX_BYTES"
		default: 65_536
		clamp:   [1_024, 1_048_576]
		disable: 0
	}
	schemes: ["shell://", "command://", "serial://", "forward://"]
	cursor: {
		rule: "cursor = start + returned_len; buffer_size stays the full length"
		utf8: "back off to the code-point boundary on text schemes"
		command_render: "split stdout then stderr inside the window; render with the same cap; 0 means no truncation; never drop a counted byte"
	}
	compensation: {
		local:  ["src/adapters/subscription/legacy.rs:372-384", "src/adapters/serial/state.rs:635-663"]
		forward: "ProducerForwarder::forward_compensate_truncation"
		floor: "saturating at zero"
	}
	unchanged: {
		meta: ["kind", "cursor", "buffer_size", "last_seq", "status"]
		mime: ["text/plain", "application/json"]
	}
}

// #InlineFastPath is FR-017 and FR-018: the atomic gate and the coalescing
// window.
// DDD role: ValueObject
#InlineFastPath: {
	gate: {
		field:     "inline_lane_count: AtomicUsize"
		owner:     "src/adapters/subscription/subscriber_lane.rs"
		increment: "false to true transition of inline_push"
		decrement: ["true to false flip", "remove_lane"]
		check:     "src/adapters/subscription/memory_registry.rs:806-811"
	}
	coalesce: {
		env:     "SSH_INLINE_PUSH_COALESCE_MS"
		default: 10
		clamp:   [0, 1_000]
		disable: 0
		carrier: "per-URI ordered channel"
		flush_at: ["window elapsed", "SSH_INLINE_PUSH_MAX_BYTES_PER_NOTIFY reached"]
		ordering: "seq minted at flush time, cursor_after after concatenation, both strictly monotonic"
	}
	async_path_unchanged: "src/adapters/subscription/lane_bridge.rs:240-249"
	cleanup: "LaneNotifierBridge::remove_inline_channel(uri) on resource end"
}

// #ChunkedBuffer is FR-021 and FR-022: the snapshot shape and its invariants.
// DDD role: ValueObject
#ChunkedBuffer: {
	shape: {
		types:       ["src/adapters/ssh/internal/shell.rs:76-79", "src/adapters/ssh/internal/async_command.rs:35-39"]
		publication: "ArcSwap<Snapshot>"
		snapshot:    "frozen 32 KiB blocks + one active tail < 32 KiB"
	}
	ops: {
		append: "small append copies only the tail; freeze once per 32 KiB; O(1) amortized"
		evict:  "drop or slice the front block; saturating at the cap"
	}
	cap: {
		shell_default:   10_485_760
		command_default: 10_485_760
		serial_default:  1_048_576
		zero:            "unbounded"
		chunk_over_cap:  "keep the tail"
	}
	produced_total: "monotonic, incremented before eviction"
	loom:           "tests/lockfree_invariants.rs"
	no_mutex:       "doc/arch/memory/constitution.md:93-96"
}

// #Wire is FR-023: the frozen surface and the three additions.
// DDD role: ValueObject
#Wire: {
	frozen: {
		tools:         "unchanged"
		arguments:     "unchanged"
		response_keys: "unchanged"
		status_values: "unchanged"
		mime_types:    "unchanged"
		error_codes:   "unchanged"
	}
	env_added: ["SSH_NOTIFY_FLUSH_NOW_MIN_MS", "SSH_RESOURCE_READ_MAX_BYTES", "SSH_INLINE_PUSH_COALESCE_MS"]
	env_kept: {
		"SSH_NOTIFY_DEBOUNCE_MS":     {default: 1_000, clamp: [5, 5_000]}
		"SSH_NOTIFY_FORCE_FLUSH_MS":  {default: 5_000, clamp: [100, 60_000]}
		"SSH_NOTIFY_KEEPALIVE_S":     {default: 30, clamp: [5, 300]}
		"SSH_NOTIFY_FLUSH_BYTES":     {default: 65_536, clamp: [1_024, 1_048_576], zero_disables: true}
	}
	check: "make tools-export-check"
}

// #Proof is FR-024: the gate, the validate baseline and the corpus updates.
// DDD role: ValueObject
#Proof: {
	gate: ["cargo fmt --all -- --check", "cargo check --all-features --all-targets", "cargo clippy --all-features -- -D warnings", "cargo build --bins", "cargo nextest run --test-threads num-cpus --lib", "cargo nextest run --test-threads num-cpus --tests --features test-fixtures", "cargo build --no-default-features --target-dir target/no-default-features"]
	audit: "exit 1 on pre-existing RUSTSEC-2026-0543 (chrono unmaintained); no new advisory"
	python: ["scripts/test_http.py", "scripts/test_transfer_progress.py", "scripts/test_v7_rsync_http.py", "scripts/test_v47_subscriptions.py", "scripts/test_v47_idempotency.py", "scripts/test_v5_adversarial.py", "scripts/test_v51_flush_bytes.py"]
	python_files_exist: true
	validate: {errors: 0, warnings: 0}
	corpus: ["session.md", "doc/arch/functional/functional.md", "doc/arch/observability/observability.md"]
	code_rules: {panic_free: true, no_new_allow: true, no_super_import: true, no_feature_comment: true}
}

// #SubscriptionStabilityAndProducerBuffers binds the pacing, the lifetime, the
// terminal paths, the read cap, the inline fast path, the buffers and the
// proof.
// DDD role: ValueObject
#SubscriptionStabilityAndProducerBuffers: {
	behavior: {
		pacing:    #DebouncerPacing
		lifetime:  #Lifetime
		terminals: #TerminalPaths
		reads:     #ReadCap
		inline:    #InlineFastPath
		buffers:   #ChunkedBuffer
	}
	wire:  #Wire
	proof: #Proof
	provenance: "five-area split by the orchestrator; mechanism registered in ADR 0009 for the owner's review"
	clarifications: {
		settled: [
			{q: "Q-3 where the read cap is applied", status: "plan D-3; shared UTF-8 window in application::read_resource, cap feeds the command renderer, 0 disables"},
			{q: "Q-8 the buffer chunk shape", status: "plan D-5; ChunkedBytes behind ArcSwap, O(1) bytes per append, O(1) eviction, windowed read, one loom model"},
			{q: "Q-9 the mux drain lifetime", status: "plan D-4; Weak-held drain exits on upgrade failure, outbound consumer exits on sender drop"},
			{q: "hot-map shape", status: "plan D-4; per-kind arrays indexed by ResourceKind::index(), zero allocations on a warm key"},
			{q: "reaper", status: "plan D-2; one Weak-held task per lane adapter, 250 ms tick, exit on upgrade failure"},
		]
	}
}
