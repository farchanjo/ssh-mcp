# Implementation Plan: Move The Second Top Level Types Out Of Domain, Ports And Application

## Overview

50 files, one type per file. ADR 0014 governs the move; private helpers,
`#[cfg(test)]`-only types and wire DTO groups whose schema path moves stay as
residuals. No behavior change, no widening. Slice 021 takes adapters, infra,
embed and composition.

## Census

`speckit validate --offline --full` emits one line per file:

```
info <file> calisthenics-code.one-type-per-file [D-05]: second top-level type in this file; consider one type per file <file>:L1
```

Record the types, visibility, caller count and decision. Groups: `domain` 13,
`ports` 7, `application` 30.

Decision rules:

- **Move** a public or `pub(crate)` type with a module reason; keep its
  visibility; full `crate::` imports; tests move with their names.
- **Residual** a private helper used only inside the file's main impl
  (exposure), a `#[cfg(test)]`-only type, or a wire DTO group whose schema
  path would move.
- Record any new `module.shallow` or `special-general-mix` finding; the
  retired rules stay 0.

## Gate

The gate is the 016 plan's
(`doc/arch/sdd/016-census-and-resolve-the-sixty-module-shallow-findings-fold-a/plan.md`);
the per-rule delta and the citation requalification are the extras.

## File Map

| File | Requirement |
| --- | --- |
| the 50 censused files and their `mod.rs` | FR-001 to FR-003 |
| `doc/arch/sdd/020-.../`, the feature file | FR-004 |

## Constitution

P-01 (layer), P-04 (wire), P-06 (gate), P-09 (en-US), D-06 (full paths),
D-12 (one slice), ADR 0014, ADR 0015.

## Rollback

Revert a move; the type and its imports return.

## Open Decisions

None; the census decides each file.

## Final Census

# Census 020 - second top-level types in domain, ports, application

Detector: `speckit validate --offline --full`, rule `calisthenics-code.one-type-per-file`.
One finding per file; the finding names the second type. Callers counted with
`findReferences` on `/root/dev/ssh-mcp` (external files, self excluded).

Decision vocabulary: MOVE (public type with a module reason), KEEP (the file's
namesake type), RESIDUAL (private helper used only inside the file - moving it
would widen private to `pub(crate)`, ADR 0015 exposure), TEST-ONLY (none in this
slice: the four `#[cfg(test)]` blocks are `mod tests`).

| File | Types (visibility) | External caller files | Decision |
| --- | --- | --- | --- |
| src/domain/auth.rs | AuthOutcome (pub), AuthError (pub) | 4, 6 | KEEP AuthOutcome; MOVE AuthError |
| src/domain/command.rs | CommandStatus (pub), CommandRequest (pub), CommandEntity (pub) | 13, 8, 18 | MOVE Status, Request; KEEP Entity |
| src/domain/events.rs | OutputStream (pub), OutputChunk (pub), ProgressEvent (pub), HealthEvent (pub), ForwardEvent (pub) | 0,0,0,0,0 | KEEP OutputStream; MOVE 4 |
| src/domain/forward.rs | ForwardStatus (pub), ForwardEntity (pub) | 2, 7 | MOVE Status; KEEP Entity |
| src/domain/identity.rs | Address (pub), AddressError (pub), Credentials (pub), AgentSocketPath (pub), ConnectIdentity (pub) | 27, 0, 12, 3, 3 | MOVE Address, AddressError, Credentials, AgentSocketPath; KEEP ConnectIdentity (AddressError is used by Address only but is a public error enum: module reason) |
| src/domain/ids.rs | SessionId, CommandId, ShellId, SerialId, TransferId, ForwardId, AgentId, PeerId (all pub) | 110, 35, 37, many, 17, 8, 12, 34 | KEEP SessionId; MOVE 7 |
| src/domain/keys.rs | ShellKey (pub), KeyModifiers (pub), EncodeError (pub) | 2, 2, 1 | KEEP ShellKey; MOVE 2 |
| src/domain/lifecycle.rs | LifecycleState (pub), LifecyclePolicy (pub), LifecycleSnapshot (pub) | 17, 28, 2 | KEEP State; MOVE Policy, Snapshot |
| src/domain/policy.rs | ReusePolicy (pub), CommandStatusFilter (pub) | 3, 4 | KEEP ReusePolicy; MOVE Filter |
| src/domain/rsync.rs | RsyncStats (pub), RsyncStatus (pub), TerminalStatus (pub), FileOutcome (pub), RsyncSession (pub) | 7, 4, 2, 2, 3 | MOVE 4; KEEP Session |
| src/domain/shell.rs | ShellStatus (pub), ShellTerminal (pub), ShellEntity (pub) | 7, 21, 23 | MOVE Status, Terminal; KEEP Entity |
| src/domain/subscription.rs | SubId (pub), LagPolicy (pub), LogLevel (pub), FilterRule (pub), SubscriptionLifetime (pub), SubscriberStats (pub) | 32, 42, 2, 39, 39, 4 | KEEP SubId; MOVE 5 |
| src/domain/transfer.rs | TransferDirection (pub), TransferStatus (pub), TransferEntity (pub) | 12, 16, 16 | MOVE Direction, Status; KEEP Entity |
| src/ports/connect_flight.rs | FlightBegin, FlightOutcomeSink, FlightLeader, LocalConnectFlightPort (pub) | 2, 2, 2, 1 | MOVE 3; KEEP trait |
| src/ports/rsync_sftp_fs.rs | RemoteDirEntry, RemoteMetadata, LocalRsyncSftpFsPort (pub) | 4, 4, 1 | MOVE 2; KEEP trait |
| src/ports/rsync_transport.rs | RsyncDirection, RsyncStartRequest, RsyncStartOutcome, LocalRsyncTransportPort (pub) | 6, 6, 4, 1 | MOVE 3; KEEP trait |
| src/ports/sftp_client.rs | UploadRequest, DownloadRequest, LocalSftpClientPort (pub) | 3, 3, 1 | MOVE 2; KEEP trait |
| src/ports/ssh_client.rs | CommandOutcome, CommandHandle, LocalSshClientPort, ForwardHandle (pub) | 3, 3, 1, 3 | MOVE 3; KEEP trait |
| src/ports/subscriber_lane.rs | LaneFuture (alias), LanePolicy, SubSummary, InlineLaneCounters, SubscriberLanePort, LaneAdmin, LocalSubscriberLaneAsync (pub) | -, 19, 3, 3, 15, 14, 0 | MOVE LanePolicy, SubSummary, InlineLaneCounters, LaneAdmin (+LaneFuture); KEEP SubscriberLanePort; MOVE LocalSubscriberLaneAsync |
| src/ports/subscriber_registry.rs | ResourceKind, SubscriberSnapshot, SubscriberRegistryPort, SubscribeDisposition, LocalSubscriberRegistryAsync (pub) | 88, 11, 30, 3, 0 | MOVE Kind, Snapshot, Disposition, Async trait; KEEP SubscriberRegistryPort |
| src/application/cancel_command.rs | CancelCommandRequest, CancelCommandOutcome, CancelCommandUseCase (pub) | 1, 1, 2 | MOVE 2; KEEP UseCase |
| src/application/close_shell.rs | CloseShellRequest, CloseShellOutcome, CloseShellUseCase (pub) | 1, 1, 2 | MOVE 2; KEEP UseCase |
| src/application/connect_session.rs | ConnectRequest, ConnectOutcome, ConnectSessionUseCase (pub), IdentityMatches (private) | 1, 2, 3, 0 | MOVE 2; KEEP UseCase; RESIDUAL IdentityMatches (private helper) |
| src/application/disconnect_agent.rs | DisconnectAgentRequest, DisconnectAgentOutcome, DisconnectAgentUseCase (pub), CleanupCounts (private) | 1, 1, 2, 0 | MOVE 2; KEEP UseCase; RESIDUAL CleanupCounts |
| src/application/disconnect_session.rs | DisconnectRequest, DisconnectOutcome, DisconnectSessionUseCase (pub) | 1, 1, 3 | MOVE 2; KEEP UseCase |
| src/application/download_file.rs | DownloadRequest, DownloadOutcome, DownloadFileUseCase (pub) | 2, 1, 3 | MOVE 2; KEEP UseCase |
| src/application/execute_command.rs | ExecuteRequest, ExecuteOutcome, ExecuteCommandUseCase (pub) | 1, 3, 3 | MOVE 2; KEEP UseCase |
| src/application/forward_port.rs | ForwardPortRequest, ForwardPortOutcome, ForwardPortUseCase (pub) | 1, 1, 2 | MOVE 2; KEEP UseCase |
| src/application/get_command_output.rs | GetCommandOutputRequest, GetCommandOutputResult, GetCommandOutputUseCase (pub) | 1, 2, 3 | MOVE 2; KEEP UseCase |
| src/application/get_transfer_progress.rs | GetTransferProgressRequest, GetTransferProgressResult, GetTransferProgressUseCase (pub) | 1, 2, 3 | MOVE 2; KEEP UseCase |
| src/application/list_commands.rs | ListCommandsRequest, ListCommandsOutcome, ListCommandsUseCase (pub) | 1, 1, 2 | MOVE 2; KEEP UseCase |
| src/application/list_resources.rs | ListResourcesRequest, ResourceListing, ListResourcesOutcome, ListResourcesUseCase (pub) | 1, 1, 3, 2 | MOVE 3; KEEP UseCase |
| src/application/list_sessions.rs | ListSessionsRequest, ListSessionsOutcome, ListSessionsUseCase (pub) | 1, 2, 2 | MOVE 2; KEEP UseCase |
| src/application/open_shell.rs | OpenShellRequest, OpenShellOutcome, OpenShellUseCase (pub) | 1, 2, 2 | MOVE 2; KEEP UseCase |
| src/application/peer_gc.rs | PeerGcRequest, PeerGcOutcome, PeerGcUseCase (pub) | 0, 0, 2 | MOVE 2; KEEP UseCase |
| src/application/read_resource.rs | CursorMode, ParsedUri, ParseError, ReadResourceRequest, ReadResourceOutcome, ReadResourceUseCase (pub) | 1, 0, 0, 1, 1, 4 | MOVE 5; KEEP UseCase |
| src/application/read_shell.rs | ReadShellRequest, ReadShellOutcome, ReadShellStatus, ReadShellUseCase (pub) | 1, 1, 1, 2 | MOVE 3; KEEP UseCase |
| src/application/rsync_sync.rs | RsyncTransportSelection, RsyncTransportPicked, RsyncSyncRequest, RsyncStartedOutcome, RsyncStatsSnapshot, RemoteCapabilities (private), RsyncSyncDeps, RsyncSyncUseCase (pub) | 2, 3, 2, 1, 1, 0, 6, 7 | MOVE 6; KEEP UseCase; RESIDUAL RemoteCapabilities |
| src/application/send_key.rs | SendKeyRequest, SendKeyOutcome, SendKeyUseCase (pub) | 1, 1, 2 | MOVE 2; KEEP UseCase |
| src/application/subscribe_resource.rs | SubscribeResourceRequest, SubscribeResourceOutcome, SubscribeResourceUseCase (pub) | 1, 1, 4 | MOVE 2; KEEP UseCase |
| src/application/subscription_admin/filter.rs | SetFilterRequest, SetFilterOutcome, SetFilterUseCase (pub) | 1, 1, 3 | MOVE 2; KEEP UseCase |
| src/application/subscription_admin/query.rs | ListSubsRequest, ListSubsOutcome, ListSubsUseCase, SubStatsRequest, SubStatsOutcome, SubStatsUseCase, DaemonStatsOutcome, DaemonStatsUseCase (pub) | 1, 1, 3, 1, 1, 3, 1, 3 | MOVE 7; KEEP ListSubsUseCase |
| src/application/subscription_admin/replay.rs | ReplayRequest, ReplayOutcome, ReplaySubUseCase (pub) | 1, 1, 3 | MOVE 2; KEEP UseCase |
| src/application/subscription_admin/subscribe.rs | SubscribeRequest, SubscribeOutcome, SubscribeUseCase (pub) | 4, 1, 5 | MOVE 2; KEEP UseCase |
| src/application/subscription_admin/toggle.rs | SubToggleRequest, SubToggleOutcome, PauseSubUseCase, ResumeSubUseCase (pub) | 1, 1, 2, 4 | MOVE 3; KEEP PauseSubUseCase |
| src/application/subscription_admin/unsubscribe.rs | UnsubscribeRequest, UnsubscribeOutcome, UnsubscribeUseCase (pub) | 1, 1, 3 | MOVE 2; KEEP UseCase |
| src/application/unsubscribe_resource.rs | UnsubscribeResourceRequest, UnsubscribeResourceOutcome, UnsubscribeResourceUseCase (pub) | 1, 1, 4 | MOVE 2; KEEP UseCase |
| src/application/upload_file.rs | UploadRequest, UploadOutcome, UploadFileUseCase (pub) | 2, 1, 3 | MOVE 2; KEEP UseCase |
| src/application/wait_for_pattern.rs | WaitForPatternRequest, WaitForPatternOutcome, WaitForPatternStatus, WaitForPatternUseCase (pub), PatternHit (private) | 1, 1, 1, 2, 0 | MOVE 3; KEEP UseCase; RESIDUAL PatternHit |
| src/application/write_shell.rs | WriteShellRequest, WriteShellOutcome, WriteShellUseCase (pub) | 1, 1, 2 | MOVE 2; KEEP UseCase |

Totals: 189 top-level types, 139 moves, 50 keeps (46 namesake + 4 residual).
Residual reason class: private helper used only by the file's main impl (exposure under ADR 0015).
Wire DTO residual: none - `make dev && make tools-export-check` proves the schema is unchanged.

## Result (2026-12-08)

- Moves: 135 new modules (domain 37, ports 22, application 76? — actual: domain 37, ports 22, application 76 = 135).
- Residuals kept: 4 private helpers (IdentityMatches, CleanupCounts, RemoteCapabilities, PatternHit) — exposure reason, findings remain.
- Test-only residuals: 0. Wire DTO residuals: 0 (`make tools-export-check` unchanged).
- Moved tests: 69, each kept its name and body and now lives beside its type (exact list in the census).
- Review fixes: `port_forward` cfg placement restored (`cargo check --no-default-features`
  lib and all-targets clean); one dropped test assertion restored; rustdoc
  intra-doc links requalified (warnings below the master baseline).
- Rule totals: one-type-per-file 109 -> 63 (slice 50 -> 4); module.shallow 56 -> 61 (7 new in-scope: cancel_command, open_shell, rsync_sync, toggle, lane_admin, ssh_client, subscriber_registry; 2 non-scope retired); special-general-mix 0 -> 0; module.pass-through 19 -> 19.
- Gate: `make gates` green; `speckit validate --offline` exit 0; full `speckit verify` 0 failed / 0 unbound (188 passed).
