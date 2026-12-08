---
name: ssh-transport
description: How ssh-mcp speaks SSH, SFTP, rsync and serial - client configuration, connect retry policy, auth order and the two auth trees, TOFU host-key trust, channel-open retry and output fan-out, PTY shell ownership, port forwarding, SFTP chunking and resume/verify, rsync transport selection and wire protocol, serial ports, and error mapping - with the file to copy for each. Use when changing a transport, auth, host-key, channel, transfer or forwarding path.
---
# SSH, SFTP, rsync and serial transports

Rules: `.claude/rules/architecture.md` (adapters may use runtime crates, never
`rmcp` outside `notifier/rmcp_*`). ADRs 0009 (serial), 0010 (SFTP resume),
0011 (rsync). RFCs and protocol specifications live in the `protocols` skill.
Where docs and code disagree, the code wins (drift list below).

## Client configuration

`build_client_config` (`src/adapters/ssh/internal/client.rs`) sets keepalive
30 s with 3 retries. `persistent=true` removes the inactivity timeout.
Compression prefers ZLIB then NONE; no host-certificate algorithm is offered.
The russh inactivity timeout is a hard-coded 5 min in
`src/adapters/ssh/russh_adapter.rs` and `persistent` disables it.
`SSH_INACTIVITY_TIMEOUT` does not reach the transport (`session.md` records it).

## Connect retry

`backon` exponential with jitter, capped by `MAX_RETRY_DELAY` (10 s).
Retryability is decided from error text by `is_retryable_error`
(`src/adapters/ssh/internal/error.rs`): auth errors never retry (account
lockout); unknown errors retry unless the text contains "ssh". Connection
refused, reset, timeout, unreachable and broken pipe retry.

## Authentication

Order: password, then an explicit key or the `~/.ssh` defaults (ed25519, ecdsa,
ecdsa_sk, ed25519_sk, rsa, dsa), then the agent last; first success wins
(`src/adapters/ssh/internal/client.rs`). The chain is an enum `Strategy`
dispatched statically because AFIT is not dyn-safe
(`src/adapters/ssh/internal/auth/chain.rs`). `KeyAuth` loads keys without a
passphrase only (`load_secret_key(path, None)`) and uses
`best_supported_rsa_hash` (`src/adapters/ssh/internal/auth/key.rs`). The agent
uses `SSH_AUTH_SOCK` (Unix) or `\\.\pipe\openssh-ssh-agent` (Windows)
(`src/adapters/ssh/internal/auth/chain.rs`).

Two auth trees exist: `src/adapters/auth/*` is the port-level routing chain with
no handshake (`AuthChainAdapter::default_chain` wired in
`src/composition/prod.rs`); the real russh handshake lives under
`src/adapters/ssh/internal/auth/`.

## Host keys

TOFU in `src/adapters/ssh/internal/session.rs`: a known host with a matching key
is accepted; a mismatch is rejected and logged "possible MITM"; an unknown host
is learned into `SSH_MCP_KNOWN_HOSTS` (default `~/.ssh/known_hosts`). Host
certificates are rejected. `SSH_MCP_INSECURE_SKIP_HOST_KEY_CHECK=true` accepts
any key with a `warn!` per check. Threat model entries TM-002 and TM-006.

## Channels and output

- Channel open retries up to 25 times, backoff 100 ms..1 s, to absorb OpenSSH
  `MaxSessions` refusals; SFTP shares the retry.
- Async exec batches output at the 8 KiB `FLUSH_THRESHOLD`, publishes through
  `ArcSwap<OutputBuffer>` plus broadcast, then `SUBSCRIPTION_REGISTRY.poke` and
  `record_bytes_with_tail`. Every terminal path ends in `broadcast_close` ->
  `end_resource`.
- PTY exec is always `xterm` 80x24 and merges stdout/stderr.
- PTY shell: open -> `request_pty` -> `request_shell`, each bounded by
  `channel_open_timeout` (default 10 s). The writer task owns the
  `ChannelWriter` and is fed by an mpsc(64); the reader flushes at a 1-byte
  threshold into an `ArcSwap<RingBuffer>` (default cap 10 MiB). Remote EOF marks
  the shell closed and keeps the repo row (`src/adapters/ssh/russh_adapter.rs`).

## Port forwarding

Feature `port_forward` (default on). Binds `0.0.0.0:<port>`; each accepted
connection runs `channel_open_direct_tcpip` + `copy_bidirectional`. Lifecycle
lines go to `forward://<id>/events`.

## Adapter rule

Never `.await` while holding a DashMap guard; clone the `Arc` first.

## SFTP

ADR 0010. `request_subsystem("sftp")` then
`SftpSession::new(channel.into_stream())`
(`src/adapters/sftp/internal/sftp.rs`). Chunks of 32 KiB, at most 10 transfers
per session (`src/adapters/sftp/internal/transfer.rs`). `resume` and `verify`
default false; the preflight plan is `Truncate | Resume | Skip`; a destination
larger than the source yields `[RESUME_OVERSHOOT]`; `verify` compares the local
streaming sha256 with the remote `sha256sum`/`dd` hash and yields
`[RESUME_MISMATCH]`. One `ProgressEvent::Tick` per chunk; repo writes are
throttled to 1 per 250 ms (`src/adapters/sftp/russh_sftp_adapter.rs`). Progress
uses `record_bytes`. `ssh_upload`/`ssh_download` `local_path` relative paths
resolve against the home directory.

## rsync

ADR 0011. Selection in `src/application/rsync_sync.rs` `select_transport`:
Wire request -> Wire if the remote protocol >= 31 else `RSYNC_VERSION_TOO_OLD`;
Sftp -> Sftp; Auto -> Wire if >= 31 else Sftp. The probe runs
`which rsync ... || echo MISSING` through `SshClientPort::execute`. Cap 4 rsync
per session. Layout `src/adapters/rsync/`: `wire/` (session, io (mplex), flist,
blocks, hash, tokens, match_, ndx, sender, receiver; a port of openrsync),
`sftp/` (walker, comparator, executor, bwlimit, probe), `types.rs`, and `fake/`
under test-fixtures.

`RSYNC_PROTOCOL=32`, `RSYNC_PROTOCOL_MIN=27`, negotiated
`min(local, remote)`; `XMIT_EXTENDED_FLAGS_MIN_PROTOCOL=28`, varint flist and
mplex framing from 30 (`wire/session.rs`). Checksums (`wire/hash.rs`): per-file
digest MD5 unseeded at protocol >= 30, MD4 with the seed prepended below; block
strong sums MD4 with the seed; the rolling sum is Adler-32 style. `-c` and `-H`
are deferred -> `SFTP_FEATURE_MISSING`. The SFTP transport probes
`posix-rename@openssh.com` (`sftp/probe.rs`). `spawn_blocking` is used only in
`wire/receiver.rs`.

## Serial

`tokio_serial::new(...).open_native_async()`; write queue 64, flush threshold
4 KiB, default buffer 1 MiB; local only. Process-wide `SERIAL_REGISTRY` with no
port trait (`src/adapters/serial/state.rs`); infra calls it directly (layer
violation, see drift).

## Error mapping

`map_connect_error` (`src/adapters/ssh/russh_adapter.rs`): "permission
denied"/"authentication"/"publickey" -> `Auth(Rejected)`, timeouts -> `Timeout`,
else `ConnectFailed`. Adapters tag messages `TAG: msg`; infra `classify_error`
promotes tags through `ARG_TAGS`, `TRANSPORT_TAGS` and `SFTP_TAGS`.

## Known pitfalls and drift

- `WireRsyncTransport::new()` is a stub; production must use `with_registry`
  (ADR 0011 bug 1).
- Strip the `host:` prefix before building the `rsync --server` argv
  (ADR 0011 bug 4).
- `split_credentials` reuses `key_pem` to carry a key path.
- `src/adapters/rsync/mod.rs` still says "Stub today".
- The comment on the client publish says inline push bypasses the debouncer,
  while ADR 0012 D3 says it must not.
- The application layer imports `adapters::rsync::sftp::probe`, against the
  layer table.

## Templates

| Need | Copy |
|---|---|
| Owned shell writer | `src/adapters/ssh/russh_adapter.rs` |
| Auth chain and strategy | `src/adapters/ssh/internal/auth/chain.rs` |
| TOFU host-key handler | `src/adapters/ssh/internal/session.rs` |
| SFTP resume and verify | `src/adapters/sftp/internal/sftp.rs` |
| Transfer cap and chunks | `src/adapters/sftp/internal/transfer.rs` |
| Rsync transport selection | `src/application/rsync_sync.rs` |
| Rsync wire session | `src/adapters/rsync/wire/session.rs` |
| Serial port state | `src/adapters/serial/state.rs` |
| Fake SSH client | `src/adapters/ssh/fake.rs` |
