# Implementation Plan: Move The Remaining Second Top Level Types Out Of Adapters, Infra, Embed And Composition

## Overview

59 files, one type per file, census committed first. ADR 0014 governs the
move; private helpers, test-only types and wire DTO groups stay. The 020
review adds three proofs: no-default-features build, line diff against master,
doc warnings against baseline. The shallow trade is reported.

**Measured outcome.** 90 types moved into 90 modules (adapters 31, infra
48, embed 11, composition 0); residual files adapters 33, infra 11, embed 4,
composition 2, plus the 4 slice-1 application residuals. One-type-per-file
63 -> 54; shallow 60 (master) -> 68 (8 new, 1 retired, listed in the census);
pass-through 13 -> 13; switch.type-code 0; special-general-mix 0. The
zero-widening rule decided: a type moves only when every private item it
needs is used only by it and its private fields are unread outside. Gates
green (2,465 / 2,728); no-default-features lib and all-targets clean; doc 86
against baseline 87; catalogue unchanged; allow/expect 175 = master; full verify 192/192. Windows type-check (`AWS_LC_SYS_NO_ASM=1 cargo check --target x86_64-pc-windows-gnu --lib`): 16 branch errors, all within master's 17 pre-existing; the `tokio::net::UnixStream` one is gone. Master's 17 Windows errors are an open item for a later feature. `cargo doc` 85 against baseline 87. Seven doc-link residuals stay in `results.rs` (a short doc link would need a doc-only import under a new lint exception). Shallow 61 -> 68; new list in the census, one retired (`connect_flight/mod.rs`).

## Census

`speckit validate --offline --full` emits one line per file:

```
info <file> calisthenics-code.one-type-per-file [D-05]: second top-level type in this file; consider one type per file <file>:L1
```

Record file, types, visibility, caller count and decision in `plan.md` before
the first edit. Groups: adapters 39, infra 12, embed 6, composition 2.

Decision rules:

- **Move** a public or `pub(crate)` type with a module reason; keep
  visibility; full `crate::` paths; tests move with names and bodies.
- **Residual** a private helper used only inside the file's main impl
  (exposure), a `#[cfg(test)]`-only type, or a wire DTO group whose schema
  path would move.
- Record every new `module.shallow` as a residual naming the extracting file.

## Proof

The gate and extra proofs:

- `make check`, `make fmt`, `make lint-dev`, `make gates`.
- `cargo check --no-default-features` lib and all-targets clean.
- `cargo doc --no-deps` warnings not above the pre-slice baseline.
- `make dev && make tools-export-check` no diff.
- Full `speckit verify` 0 failed, 0 unbound; two `speckit validate --offline`
  runs; per-rule before/after.
- Each moved test body and doc comment diffed against master; no dropped line.
- CHANGELOG `[Unreleased]` line (docs-lead).

## File Map

| File | Requirement |
| --- | --- |
| the 59 censused files and their `mod.rs` | FR-001 to FR-003 |
| `doc/arch/sdd/021-.../`, the feature file | FR-004 |
| `CHANGELOG.md` | FR-004 (docs-lead) |

## Constitution

P-01 (layer), P-04 (wire), P-06 (gate), P-09 (en-US), D-06 (full paths),
D-12 (one slice), ADR 0014, ADR 0015.

## Rollback

Revert a move; the type and its imports return.

## Open Decisions

None; the census decides each file.

## Final Census

# Census 021 - remaining second top-level types (adapters, infra, embed, composition)

Detector: `speckit validate --offline --full`, rule `calisthenics-code.one-type-per-file`.
Zero-widening rule: a type moves only when every private item it needs is used only by it (the item moves too and stays private) and its private fields are unread outside; otherwise it stays. Module declarations keep the master visibility (`pub(crate) mod` stays `pub(crate) mod`).

| File | Moved types | Kept types | Decision |
| --- | --- | --- | --- |
| src/adapters/auth/chain.rs | AgentAuth | StrategyKind, AuthChainAdapter | partial: AuthChainAdapter - private `authenticate` also used elsewhere |
| src/adapters/capability/registry.rs | PeerCapabilities | CapabilityFlag, CapabilityRegistry | partial: CapabilityRegistry - private field `peers` read outside |
| src/adapters/connect_flight/mod.rs | ConnectFlightAdapter | - | resolved |
| src/adapters/lifecycle/cascade.rs | - | SessionEntry, CascadeCoordinator | residual: CascadeCoordinator - private `SESSION_ACTIVE` also used elsewhere |
| src/adapters/lifecycle/leak_risk.rs | LeakRiskSeverity | LeakRiskAlert | resolved |
| src/adapters/lifecycle/leak_watcher.rs | LeakWatcherHandle | LeakWatcherConfig, LeakWatcher | partial: LeakWatcher - private `scan_loop` also used elsewhere |
| src/adapters/lifecycle/refcount.rs | - | LifecycleScanEntry, ResourceLifecycle, RefcountedLifecycleAdapter | residual: ResourceLifecycle - private `cas_state` also used elsewhere; RefcountedLifecycleAdapter - private `swap_state` also used elsewhere |
| src/adapters/notifier/rmcp_peer.rs | RmcpNotifier | PeerTable | resolved |
| src/adapters/notifier/rmcp_peer_handle.rs | - | PeerKey, RmcpPeerHandle | main type keeps private companions |
| src/adapters/rsync/fake/transport.rs | - | FakeRsyncTransportCall, StartOutcome, RecvOutcome, CloseOutcome, AtomicQueue, FakeRsyncTransport, FakeRsyncTransportInner | residual: FakeRsyncTransport - private `RecvOutcome` also used elsewhere |
| src/adapters/rsync/sftp/comparator.rs | CompareOpts | Direction, SyncAction | partial: SyncAction - private field `target` read outside |
| src/adapters/rsync/sftp/fake.rs | - | Entry, Node, Knobs, Inner, FakeRsyncSftpFs | residual: FakeRsyncSftpFs - private `new_dir` also used elsewhere |
| src/adapters/rsync/sftp/mod.rs | ExecutorStats | PatternList, SftpRsyncOpts, LaneState, SftpRsyncTransport, WalkedTrees, SyncPlan, ExecutorWiring, NoopFs, SetstatArgs, ChunkLoopOutcome, ChunkPaths, ChunkStep, ChunkPull, ChunkLoopState, SftpExecutor | partial: SftpRsyncOpts - private `DEFAULT_FILE_LIST_LIMIT` also used elsewhere; SftpRsyncTransport - private `STUB_DETAIL` also used elsewhere; NoopFs - private `new` also used elsewhere; SftpExecutor - private `join_root` also used elsewhere |
| src/adapters/rsync/sftp/probe.rs | ProbeOutcome | SftpFeatures | resolved |
| src/adapters/rsync/sftp/walker.rs | SftpWalker | RsyncEntry | resolved |
| src/adapters/rsync/types.rs | RsyncTransportKind, SkipReason, PreserveFlags | FileKind, RsyncProgressEvent | partial: RsyncProgressEvent - private field `files_planned` read outside |
| src/adapters/rsync/wire/blocks.rs | - | BlockSig, BlockSet, BlockSetPrologue | residual: BlockSet - private `strong_len_default` also used elsewhere |
| src/adapters/rsync/wire/flist.rs | FlistSendOpts, FlistRecvOpts | Flist, FlistFilters | partial: FlistFilters - private `is_included` also used elsewhere |
| src/adapters/rsync/wire/io.rs | - | MplexTag, MplexReader, MplexWriter | residual: MplexReader - private `dispatch_oob_frame` also used elsewhere; MplexWriter - private field `inner` read outside |
| src/adapters/rsync/wire/match_.rs | - | BlockHashtable, MatchState, MatchedBlock | main type keeps private companions |
| src/adapters/rsync/wire/mod.rs | - | LaneState, WireRsyncTransport | residual: WireRsyncTransport - private `run_wire_session` also used elsewhere |
| src/adapters/rsync/wire/receiver.rs | - | ReceiverApplyOpts, ReceiverCtx, Token, ZeroStats | main type keeps private companions |
| src/adapters/rsync/wire/sender.rs | - | SenderCtx, ZeroStats | main type keeps private companions |
| src/adapters/serial/state.rs | SerialWriteError | SerialStopBits, SerialParity, SerialFlowControl, SerialConfig, SerialOpenError, SerialPortState, SerialRegistry, SerialDataBits | partial: SerialParity - private `into_tokio` also used elsewhere; SerialFlowControl - private `into_tokio` also used elsewhere; SerialConfig - private `new` also used elsewhere; SerialOpenError - private field `path` read outside; SerialPortState - private `DEFAULT_MAX_BUFFER_SIZE` also used elsewhere; SerialRegistry - private `new` also used elsewhere |
| src/adapters/sftp/fake.rs | - | FakeSftpCall, UploadOutcome, DownloadOutcome, CancelOutcome, FakeSftpClient, FakeSftpClientInner | residual: FakeSftpClient - private `CancelOutcome` also used elsewhere |
| src/adapters/sftp/internal/sftp.rs | ResumePlan | TransferShared, VerifyDirection | resolved |
| src/adapters/sftp/russh_sftp_adapter.rs | - | SshHandleRegistry, TransferControl, InflightTransfers, RusshSftpAdapter, SharedBundle, ProgressWatcherState | residual: RusshSftpAdapter - private `spawn_progress_watcher` also used elsewhere |
| src/adapters/ssh/fake.rs | - | FakeSshCall, ConnectOutcome, HealthOutcome, DisconnectOutcome, ExecuteAsyncOutcome, ExecuteOutcome, OpenShellOutcome, WriteShellOutcome, CloseShellOutcome, FakeSshClient, FakeSshClientInner | residual: FakeSshClient - private `CloseShellOutcome` also used elsewhere |
| src/adapters/ssh/internal/async_command.rs | RunningCommand | OutputBuffer, OutputChunk | partial: OutputChunk - private field `data` read outside |
| src/adapters/ssh/internal/auth/chain.rs | AgentAuth | Strategy, AuthChain | partial: AuthChain - private `name` also used elsewhere |
| src/adapters/ssh/internal/command_async.rs | - | CollectStop, CollectBuffers | main type keeps private companions |
| src/adapters/ssh/internal/shell.rs | WriteRequest, RunningShell, RingBuffer | ChannelWriter | resolved |
| src/adapters/ssh/internal/status_sink.rs | - | NoopCommandStatusSink, NoopShellStatusSink, NoopTransferStatusSink, NoopCommandRegistrationSink, NoopShellRegistrationSink, NoopTransferRegistrationSink, NoopForwardRegistrationSink | residual: NoopShellStatusSink - private `SinkFuture` also used elsewhere; NoopTransferStatusSink - private `SinkFuture` also used elsewhere; NoopCommandRegistrationSink - private `SinkFuture` also used elsewhere; NoopShellRegistrationSink - private `SinkFuture` also used elsewhere; NoopTransferRegistrationSink - private `SinkFuture` also used elsewhere; NoopForwardRegistrationSink - private `SinkFuture` also used elsewhere |
| src/adapters/ssh/internal/types.rs | AsyncCommandStatus, AsyncCommandInfo, ShellStatus, ShellInfo | SshCommandResponse | resolved |
| src/adapters/ssh/russh_adapter.rs | CommandRecord, ShellRecord | RusshAdapterConfig, SessionRecord, RusshAdapter, ForwardRecord, ForwardRoute, ShellReaderHandles | partial: RusshAdapter - private `drop_handle_quietly` also used elsewhere |
| src/adapters/subscription/channel_mux.rs | - | LaneDrain, ChannelMuxAdapter, WaitOutcome | residual: ChannelMuxAdapter - private `LaneDrain` also used elsewhere |
| src/adapters/subscription/legacy.rs | SubscriberHandle, PeerProgress | ResourceKind, SubscriptionRegistry, DebouncerChannels | partial: SubscriptionRegistry - private `flush_state` also used elsewhere |
| src/adapters/subscription/memory_registry.rs | PeerProgress | Subscriber, MemoryRegistry, DebouncerConfig, DebouncerChannels | partial: MemoryRegistry - private `DebouncerChannels` also used elsewhere |
| src/adapters/subscription/subscriber_lane.rs | - | LaneMsg, FilterPipeline, FilterState, LaneAtomics, LaneState, SubscriberLaneAdapter | residual: FilterPipeline - private `FilterState` also used elsewhere; LaneState - private `snapshot` also used elsewhere; SubscriberLaneAdapter - private `lane_dispatch` also used elsewhere |
| src/application/connect_session.rs | - | ConnectSessionUseCase, IdentityMatches | main type keeps private companions |
| src/application/disconnect_agent.rs | - | DisconnectAgentUseCase, CleanupCounts | main type keeps private companions |
| src/application/rsync_sync.rs | - | RsyncSyncUseCase, RemoteCapabilities | main type keeps private companions |
| src/application/wait_for_pattern.rs | - | WaitForPatternUseCase, PatternHit | main type keeps private companions |
| src/composition/embed.rs | - | EmbedTransport, DaemonRuntimeConfig, DaemonTasks | main type keeps private companions |
| src/composition/status_sinks.rs | - | RepoCommandStatusSink, RepoShellStatusSink, RepoTransferStatusSink, RepoCommandRegistrationSink, RepoShellRegistrationSink, RepoTransferRegistrationSink, RepoForwardRegistrationSink | residual: RepoShellStatusSink - private `SinkFuture` also used elsewhere; RepoTransferStatusSink - private `mutate_persist` also used elsewhere; RepoCommandRegistrationSink - private `SinkFuture` also used elsewhere; RepoShellRegistrationSink - private `SinkFuture` also used elsewhere; RepoTransferRegistrationSink - private `SinkFuture` also used elsewhere; RepoForwardRegistrationSink - private `SinkFuture` also used elsewhere |
| src/embed/cli.rs | CliParseError, Subcmd, DaemonArgs, RunArgs, ShellArgs | Cli, RunArgsAccum | resolved |
| src/embed/dispatcher.rs | DispatchError | DispatchOutcome, AckIds | resolved |
| src/embed/duplex_transport.rs | - | EmbedError, EmbedHandle | residual: EmbedHandle - private field `server_task` read outside |
| src/embed/formatter.rs | FormatError, NdjsonWriter | Event | resolved |
| src/embed/parser.rs | ParseError, ParseOutcome | Op, NdjsonReader, LineStatus | partial: NdjsonReader - private `LineStatus` also used elsewhere |
| src/embed/signals.rs | GraceTimeout | OpenedSignals | resolved |
| src/infra/mcp/args/connection.rs | SshConnectArgs, SshDisconnectArgs, SshDisconnectAgentArgs, SshDisconnectManyArgs | ReusePolicy, SshSessionsArgs | partial: SshSessionsArgs - private `default_max_items` also used elsewhere |
| src/infra/mcp/args/execute.rs | - | CommandStatus, SshExecArgs, SshExecOutputArgs, SshCommandsArgs, SshExecCancelArgs, SshRunArgs, SshExecBatchArgs | residual: SshExecArgs - private `default_command_timeout` also used elsewhere; SshExecOutputArgs - private `default_wait_timeout` also used elsewhere; SshCommandsArgs - private `default_max_items` also used elsewhere; SshExecCancelArgs - private `default_output_bytes` also used elsewhere; SshRunArgs - private `default_disconnect_after` also used elsewhere; SshExecBatchArgs - private `default_stop_early` also used elsewhere |
| src/infra/mcp/args/rsync.rs | SshRsyncCancelArgs, SshRsyncStatsArgs | RsyncTransportArg, PreserveFlagsArg, RsyncOptsArg, SshRsyncArgs | partial: PreserveFlagsArg - private field `clippy` read outside; RsyncOptsArg - private field `clippy` read outside; SshRsyncArgs - private `default_release` also used elsewhere |
| src/infra/mcp/args/serial.rs | SerialListPortsArgs, SerialListOpenArgs, SerialCloseArgs, SerialWriteArgs | SerialOpenArgs, SerialPressArgs | partial: SerialPressArgs - private `default_repeat` also used elsewhere |
| src/infra/mcp/args/sftp.rs | - | SshUploadArgs, SshDownloadArgs, SshTransferProgressArgs | residual: SshDownloadArgs - private `default_verify` also used elsewhere; SshTransferProgressArgs - private `default_wait_timeout` also used elsewhere |
| src/infra/mcp/args/shell.rs | SshShellWriteArgs, SshShellCloseArgs | SshShellOpenArgs, SshShellPressArgs, SshShellReadArgs, SshShellWaitForArgs | partial: SshShellPressArgs - private `default_modifier` also used elsewhere; SshShellReadArgs - private `default_output_bytes` also used elsewhere; SshShellWaitForArgs - private `default_output_bytes` also used elsewhere |
| src/infra/mcp/args/subscription.rs | SubCloseArgs, SubPauseArgs, SubResumeArgs, SubFilterArgs, SubListArgs, SubStatsArgs, SubStatsAllArgs | LifetimeKind, SubOpenArgs, SubReplayArgs | partial: SubOpenArgs - private `default_lifetime_kind` also used elsewhere; SubReplayArgs - private `default_replay_cursor` also used elsewhere |
| src/infra/mcp/idempotency.rs | IdempotencyOutcome, KeyOutcome | CachedResponse, CacheSlot, PendingSlot, IdempotencyCache, ClaimOutcome, ClaimGuard | partial: IdempotencyCache - private `PendingSlot` also used elsewhere; ClaimOutcome - private `guard` also used elsewhere; ClaimGuard - private `abandon_pending` also used elsewhere |
| src/infra/mcp/progress.rs | - | ProgressEmitter, EmitterState | main type keeps private companions |
| src/infra/mcp/render/rsync.rs | StartedRender | RsyncTransportLabel | resolved |
| src/infra/mcp/results.rs | SshDisconnectResult, SshSessionsResult, SshDisconnectAgentResult, SshExecResult, SshExecOutputResult, SshExecCancelResult, SshShellOpenResult, SshShellWriteResult, SshShellPressResult, SshShellReadResult, SshShellWaitForResult, SshShellCloseResult, SshUploadResult, SshDownloadResult, SshTransferProgressResult, SshForwardResult, SshRunResult, SerialOpenResult, SerialCloseResult, SerialWriteResult, SerialPressResult, SerialOpenEntry, SerialListOpenResult, SerialListPortsResult | SessionEntry, CommandEntry, SshCommandsResult, SshDisconnectManyEntry, SshDisconnectManyResult, SshExecuteBatchEntry, SshExecBatchResult, SshConnectResult | partial: SshDisconnectManyResult - a short doc link would need a doc-only import under a new lint exception; SshCommandsResult - a short doc link would need a doc-only import under a new lint exception; SshDisconnectManyEntry - a short doc link would need a doc-only import under a new lint exception; SshExecuteBatchEntry - a short doc link would need a doc-only import under a new lint exception; SshExecBatchResult - a short doc link would need a doc-only import under a new lint exception; SshConnectResult - a short doc link would need a doc-only import under a new lint exception; CommandEntry - a short doc link would need a doc-only import under a new lint exception |
| src/infra/mcp/tool_router.rs | InitialBufferPeek, NoopIdLister | LookupTarget, KeyResolution, ConnectOrigin, BatchIteration, BatchOutcome, BatchSettings, BatchStep | resolved |

Totals: 63 findings in 59 slice files (+4 application residuals). 90 types moved; 54 files residual; 9 resolved.

## Schema/lint residuals in `results.rs`

CommandEntry/SshCommandsResult, SshDisconnectManyEntry/SshDisconnectManyResult, SshExecuteBatchEntry/SshExecBatchResult and SessionEntry/SshConnectResult keep master short doc links in the same file: only a lint exception would be real; `outputSchemaBytes` is unchanged.

## New `module.shallow` findings

`module.shallow` 61 -> 68. New: src/adapters/connect_flight/connect_flight_adapter.rs, src/adapters/serial/state.rs, src/adapters/ssh/internal/auth/agent_auth.rs, src/adapters/ssh/internal/shell.rs, src/embed/parser.rs, src/infra/mcp/args/serial.rs, src/infra/mcp/args/shell.rs, src/infra/mcp/args/ssh_connect_args.rs. Retired: src/adapters/connect_flight/mod.rs.

## PeerProgress

Two distinct types; `legacy_peer_progress.rs` and `memory_peer_progress.rs`.
