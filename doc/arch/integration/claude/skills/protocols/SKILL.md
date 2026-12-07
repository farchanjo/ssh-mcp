---
name: protocols
description: The protocol standards behind ssh-mcp - SSH RFCs, OpenSSH extensions, the SFTP v3 draft, SCP, the rsync wire protocol, MCP revisions and the supporting formats - with what the code implements and where. Use when touching transports, auth, host keys, SFTP, rsync, MCP negotiation or wire formats.
---
# Protocol standards behind ssh-mcp

Facts below were checked on 2026-12-07 against the official sources linked in
each row. The code is the behavior that ships; this skill ties each standard to
the file that implements or deliberately skips it. Transport procedures live in
the `ssh-transport` skill; the MCP surface lives in the `mcp-server` skill.

## SSH core

Proposed Standard, January 2006.

| Id | Title | Status/updates | Sections that matter | Where ssh-mcp touches it |
|---|---|---|---|---|
| [RFC 4250](https://www.rfc-editor.org/info/rfc4250) | Assigned Numbers | PS, Jan 2006; updated by [RFC 8268](https://www.rfc-editor.org/info/rfc8268), [RFC 9142](https://www.rfc-editor.org/info/rfc9142), [RFC 9519](https://www.rfc-editor.org/info/rfc9519) | Message numbers and assignments | `src/adapters/ssh/internal/` |
| [RFC 4251](https://www.rfc-editor.org/info/rfc4251) | Architecture | PS, Jan 2006; updated by [RFC 8308](https://www.rfc-editor.org/info/rfc8308), [RFC 9141](https://www.rfc-editor.org/info/rfc9141) | Architecture (section numbers not verified) | `src/adapters/ssh/` |
| [RFC 4252](https://www.rfc-editor.org/info/rfc4252) | Authentication Protocol | PS, Jan 2006; updated by [RFC 8308](https://www.rfc-editor.org/info/rfc8308), [RFC 8332](https://www.rfc-editor.org/info/rfc8332) | §5 requests (§5.2 "none"), §7 publickey (REQUIRED), §8 password, §9 hostbased; no keyboard-interactive section | `src/adapters/ssh/internal/auth/`, `src/adapters/auth/` |
| [RFC 4253](https://www.rfc-editor.org/info/rfc4253) | Transport Layer | PS, Jan 2006; updated by [RFC 6668](https://www.rfc-editor.org/info/rfc6668), [RFC 8268](https://www.rfc-editor.org/info/rfc8268), [RFC 8308](https://www.rfc-editor.org/info/rfc8308), [RFC 8332](https://www.rfc-editor.org/info/rfc8332), [RFC 8709](https://www.rfc-editor.org/info/rfc8709), [RFC 8758](https://www.rfc-editor.org/info/rfc8758), [RFC 9142](https://www.rfc-editor.org/info/rfc9142) | §4.2 version exchange, §6 binary packet (§6.1 max length), §7 key exchange (§7.1 negotiation), §8 DH, §9 re-exchange, §10 service request | `src/adapters/ssh/internal/client.rs` |
| [RFC 4254](https://www.rfc-editor.org/info/rfc4254) | Connection Protocol | PS, Jan 2006; updated by [RFC 8308](https://www.rfc-editor.org/info/rfc8308) | §4 global requests, §5 channels (§5.2 window/WINDOW_ADJUST), §6.2 pty-req, §6.5 shell/exec/subsystem, §6.7 window-change, §6.8 xon-xoff, §6.9 signal, §6.10 exit-status/exit-signal, §7.1 tcpip-forward/cancel-tcpip-forward, §7.2 forwarded-tcpip/direct-tcpip, §8 terminal modes | `src/adapters/ssh/russh_adapter.rs`, `internal/async_command.rs`, `internal/shell.rs` |

## SSH extensions

| Id | Title | Status/updates | Sections that matter | Where ssh-mcp touches it |
|---|---|---|---|---|
| [RFC 4255](https://www.rfc-editor.org/info/rfc4255) | SSHFP: Using DNS to Securely Publish Secure Shell (SSH) Key Fingerprints | PS; [RFC 6594](https://www.rfc-editor.org/info/rfc6594) adds SHA-256/ECDSA | DNS SSHFP records | Not used by ssh-mcp |
| [RFC 4256](https://www.rfc-editor.org/info/rfc4256) | Generic Message Exchange Authentication (keyboard-interactive) | PS | §3.1, §3.2 INFO_REQUEST, §3.4 INFO_RESPONSE; msg 60/61 | Not in the ssh-mcp auth chain |
| [RFC 4335](https://www.rfc-editor.org/info/rfc4335) | SSH Break Extension | PS | Break request (section numbers not verified) | No ssh-mcp call site |
| [RFC 4419](https://www.rfc-editor.org/info/rfc4419) | Diffie-Hellman Group Exchange | PS; updated by [RFC 8270](https://www.rfc-editor.org/info/rfc8270) | Group exchange (section numbers not verified) | KEX in `src/adapters/ssh/internal/client.rs` |
| [RFC 4716](https://www.rfc-editor.org/info/rfc4716) | SSH Public Key File Format | Informational; updated by [RFC 9519](https://www.rfc-editor.org/info/rfc9519) | Key file format | Cited in `docs/LLM_GUIDE.md` for key errors |
| [RFC 5656](https://www.rfc-editor.org/info/rfc5656) | ECC in SSH Transport | PS | ECDSA/EdDSA KEX and host keys (section numbers not verified) | `src/adapters/ssh/internal/auth/key.rs` |
| [RFC 6668](https://www.rfc-editor.org/info/rfc6668) | SHA-2 MACs | PS | hmac-sha2-* (section numbers not verified) | Preferred algorithms in `src/adapters/ssh/internal/client.rs` |
| [RFC 8268](https://www.rfc-editor.org/info/rfc8268) | More MODP groups | PS | Additional DH groups (section numbers not verified) | KEX defaults |
| [RFC 8308](https://www.rfc-editor.org/info/rfc8308) | Extension negotiation | PS | §2.1 ext-info-c/-s, §2.3 SSH_MSG_EXT_INFO, §3.1 server-sig-algs | `best_supported_rsa_hash` in `src/adapters/ssh/internal/auth/key.rs` |
| [RFC 8332](https://www.rfc-editor.org/info/rfc8332) | rsa-sha2-256/512 | PS | RSA SHA-2 signatures (section numbers not verified) | The adapter's `best_supported_rsa_hash` |
| [RFC 8709](https://www.rfc-editor.org/info/rfc8709) | Ed25519/Ed448 keys | PS | EdDSA host and user keys (section numbers not verified) | Key auth and TOFU in `src/adapters/ssh/internal/session.rs` |
| [RFC 8731](https://www.rfc-editor.org/info/rfc8731) | curve25519/curve448 KEX | PS | Curve KEX (section numbers not verified) | KEX defaults |
| [RFC 9142](https://www.rfc-editor.org/info/rfc9142) | KEX recommendations | PS; updates [RFC 4250](https://www.rfc-editor.org/info/rfc4250), [RFC 4253](https://www.rfc-editor.org/info/rfc4253), [RFC 4432](https://www.rfc-editor.org/info/rfc4432), [RFC 4462](https://www.rfc-editor.org/info/rfc4462) | Algorithm recommendations (section numbers not verified) | Algorithm choice in `build_client_config` |
| [RFC 9987](https://www.rfc-editor.org/info/rfc9987) | Secure Shell (SSH) Agent Protocol | PS, May 2026; was draft-ietf-sshm-ssh-agent-16 | §7.1 agent-forward, §7.2 agent-req (legacy auth-agent-req@openssh.com), §7.3 agent-connect (legacy auth-agent@openssh.com) | Agent auth via `SSH_AUTH_SOCK` / named pipe in `src/adapters/ssh/internal/auth/agent.rs`; forwarding not implemented as far as the facts show |
| [RFC 9941](https://www.rfc-editor.org/info/rfc9941) | sntrup761x25519-sha512 | Informational; sshm WG | Post-quantum hybrid KEX | Offered by the russh KEX set |
| [RFC 10042](https://www.rfc-editor.org/info/rfc10042) | ML-KEM hybrid | Informational; sshm WG | ML-KEM hybrid KEX | Offered by the russh KEX set |

## OpenSSH PROTOCOL

Source: `github.com/openssh/openssh-portable/blob/master/PROTOCOL`, revision
1.61, 2026/10/30.

| Id | Title | Status/updates | Sections that matter | Where ssh-mcp touches it |
|---|---|---|---|---|
| PROTOCOL §1.5 | ETM MACs | Current | Encrypt-then-MAC variants | Preferred MACs in `build_client_config` |
| PROTOCOL §1.7 | chacha20-poly1305@openssh.com | Current | AEAD cipher | Preferred ciphers |
| PROTOCOL §1.8 | ping@openssh.com | Current | Keepalive request | Keepalive path in `src/adapters/ssh/internal/client.rs` |
| PROTOCOL §1.9 | Strict KEX | Current; Terrapin fix; draft-ietf-sshm-strict-kex-03 | Strict key exchange | KEX in the russh client |
| PROTOCOL §1.10 | EXT_INFO during userauth | Current | Extension messages mid-auth | Auth chain |
| PROTOCOL §2.2 | no-more-sessions@openssh.com | Current | Session exhaustion signal | Global requests |
| PROTOCOL §2.4 | streamlocal | Current | Unix-socket forwarding | Not implemented; forwarding is tcpip only |
| PROTOCOL §2.5 | hostkeys-00@openssh.com / hostkeys-prove-00 | Current; draft-ietf-sshm-hostkey-update-02 | Host-key update | Not implemented |
| PROTOCOL §3.1 | publickey-hostbound | Current | Host-bound key signatures | Not implemented |
| PROTOCOL §5.5 | Agent extensions | Current; continues in PROTOCOL.agent | Agent message extensions | Agent auth module |
| keepalive@openssh.com | Keepalive request | Not in PROTOCOL; source only (`clientloop.c` `server_alive_check`, global request with want_reply=1) | Liveness probe | Keepalive configuration |
| sshd(8) | SSH_KNOWN_HOSTS FILE FORMAT | Current; https://man.openbsd.org/sshd.8 | Hashed `\|1\|` names, @cert-authority, @revoked | TOFU in `src/adapters/ssh/internal/session.rs` |

## SFTP

| Id | Title | Status/updates | Sections that matter | Where ssh-mcp touches it |
|---|---|---|---|---|
| draft-ietf-secsh-filexfer-02 | SSH File Transfer Protocol | October 2001 = version 3, the only version OpenSSH implements | §3 packet types (INIT=1 ... EXTENDED_REPLY=201), §6.3 OPEN pflags READ/WRITE/APPEND/CREAT/TRUNC/EXCL, §6.4 READ/WRITE, §7 STATUS codes OK=0..OP_UNSUPPORTED=8, §8 extensions | `src/adapters/sftp/internal/sftp.rs`, `internal/transfer.rs` |
| draft-ietf-secsh-filexfer-13 | SSH File Transfer Protocol v6 | July 2006 = version 6; expired, never an RFC | Version 6 packet set | Not negotiated; the client speaks v3 only |
| RFC 4254 §6.5 | Subsystem request | PS | Starts the `sftp` subsystem | `request_subsystem("sftp")` in `src/adapters/sftp/internal/sftp.rs` |
| PROTOCOL §4.1 | SYMLINK arguments | Current | Arguments are reversed from the draft | Symlink handling |
| PROTOCOL §4.2 | Extensions in SSH_FXP_VERSION | Current | Extension advertisement | Extension handling |
| PROTOCOL §4.3 | posix-rename@openssh.com | Current | Atomic rename | Probed by `src/adapters/rsync/sftp/probe.rs` |
| PROTOCOL §4.4 | statvfs / fstatvfs | Current | Filesystem statistics | SFTP feature probe |
| PROTOCOL §4.5 | hardlink@openssh.com | Current | Hard links | Deferred -> `SFTP_FEATURE_MISSING` |
| PROTOCOL §4.6 | fsync@openssh.com | Current | Durable flush | SFTP feature probe |
| PROTOCOL §4.7 | lsetstat@openssh.com | Current | Symlink stat | SFTP feature probe |
| PROTOCOL §4.8 | limits@openssh.com | Current | Server limits | SFTP feature probe |
| PROTOCOL §4.9 | expand-path@openssh.com | Current | Home-directory expansion | SFTP feature probe |
| PROTOCOL §4.10 | copy-data | Current | Server-side copy | SFTP feature probe |
| PROTOCOL §4.11 | home-directory@openssh.com | Current | Home directory | SFTP feature probe |
| PROTOCOL §4.12 | users-groups-by-id@openssh.com | Current | Id mapping | SFTP feature probe |

## SCP

| Id | Title | Status/updates | Sections that matter | Where ssh-mcp touches it |
|---|---|---|---|---|
| scp(1) | Secure copy | No RFC; HISTORY says based on BSD rcp; OpenSSH 9.0 (2022-04-08) made scp use SFTP by default, `-O` selects legacy SCP | Legacy wire format | ssh-mcp implements no scp; file transfer is SFTP (`ssh_upload`/`ssh_download`) and rsync |

## rsync

No RFC. ssh-mcp uses remote-shell mode (`rsync --server` over an SSH exec
channel), documented in rsync(1) "USING RSYNC-DAEMON FEATURES VIA A
REMOTE-SHELL CONNECTION"; `--server` is not a documented option.

| Id | Title | Status/updates | Sections that matter | Where ssh-mcp touches it |
|---|---|---|---|---|
| TR-CS-96-05 | The rsync algorithm (Tridgell & Mackerras, ANU) | June 1996; https://rsync.samba.org/tech_report/ | Rolling and strong checksums, block matching | `src/adapters/rsync/wire/` |
| PhD thesis | Efficient Algorithms for Sorting and Synchronization (Tridgell, ANU) | 1999; https://www.samba.org/~tridge/phd_thesis.pdf | Sorting and synchronization | `src/adapters/rsync/wire/` |
| csprotocol.txt | Daemon protocol (@RSYNCD:, TCP 873) | Stale; says 31 is newest | Daemon handshake | Remote-shell mode only |
| NEWS.md protocol 30 | Protocol 30 | rsync 3.0.0, 2008-03-01 | Protocol 30 changes | Negotiated floor `RSYNC_PROTOCOL_MIN=27` |
| NEWS.md protocol 31 | Protocol 31 | rsync 3.1.0 (2013-09-28) through 3.3.0 | Varint flist, mplex framing | Wire requires remote >= 31 |
| NEWS.md protocol 32 | Protocol 32 | rsync 3.4.0 (2025-01-15) through 3.5.0 | Current wire behavior | `RSYNC_PROTOCOL=32`, negotiated `min(local, remote)` |
| NEWS.md protocol 33 | Protocol 33 | rsync 3.5.1 (2026-09-21) and 3.5.2 | Newest protocol | Not negotiated |
| [RFC 1320](https://www.rfc-editor.org/info/rfc1320) | MD4 | Historic; obsoleted by [RFC 6150](https://www.rfc-editor.org/info/rfc6150) | MD4 digest | Seeded block sums and pre-30 file digests in `wire/hash.rs` |
| [RFC 1321](https://www.rfc-editor.org/info/rfc1321) | MD5 | Informational; updated by [RFC 6151](https://www.rfc-editor.org/info/rfc6151) | MD5 digest | Unseeded file digest at protocol >= 30 |
| [RFC 6150](https://www.rfc-editor.org/info/rfc6150) | MD4 to Historic | Informational | MD4 status | `wire/hash.rs` |
| [RFC 6151](https://www.rfc-editor.org/info/rfc6151) | MD5/HMAC-MD5 security considerations | Informational | MD5 status | `wire/hash.rs` |
| --cc | Checksum choice | `auto`, `xxh128`, `xxh3`, `xxh64`, `md5`, `md4`, `sha1`, `none`; xxh64 and negotiation in 3.2.0, xxh3/xxh128 in 3.2.2 | Checksum negotiation | MD4/MD5 only; no xxhash negotiation |

## MCP

Revisions: `modelcontextprotocol.io/specification/versioning` lists 2024-11-05,
2025-03-26, 2025-06-18, 2025-11-25, 2026-07-28 (current) and draft.

| Id | Title | Status/updates | Sections that matter | Where ssh-mcp touches it |
|---|---|---|---|---|
| 2025-11-25 | Lifecycle | Revision | initialize -> notifications/initialized; server echoes the requested version or offers its latest (unsupported example -32602); stdio newline-delimited, no embedded newlines, logs on stderr | `initialize` in `src/infra/mcp/tool_router.rs` |
| 2025-11-25 | Streamable HTTP | Revision | MUST validate Origin and answer 403 when invalid, SHOULD bind 127.0.0.1, `MCP-Session-Id` visible ASCII 0x21-0x7E, 404 = session expired, DELETE terminates, `MCP-Protocol-Version` defaults to 2025-03-26 when absent, resume with Last-Event-ID; no Host-header rule in the spec | `src/composition/prod.rs`, `src/adapters/notifier/rmcp_peer.rs` |
| 2025-11-25 | Resources | Revision | resources/list, /read, /templates/list (RFC 6570), /subscribe, notifications/resources/updated, notifications/resources/list_changed; capabilities subscribe, listChanged; not found -32002 | `src/infra/mcp/resource_handlers.rs`, `resource_templates.rs` |
| 2025-11-25 | Tools | Revision | structuredContent, outputSchema (server MUST conform), JSON Schema 2020-12 default, isError versus protocol errors, names 1-128 chars [A-Za-z0-9_.-] | `src/infra/mcp/tool_router.rs`, `results.rs`, `helpers/structured.rs` |
| 2025-11-25 | Prompts | Revision | prompts/list, prompts/get, notifications/prompts/list_changed | `src/infra/mcp/prompts.rs` |
| 2026-07-28 | Current revision | Changelog | Removes initialize/initialized (version per request in `_meta` `io.modelcontextprotocol/protocolVersion`), adds mandatory server/discover, removes Mcp-Session-Id, GET stream, Last-Event-ID and ping, replaces resources/subscribe with subscriptions/listen, changes resource-not-found -32002 -> -32602, requires Mcp-Method and Mcp-Name headers, keeps Origin validation/403 | Unsupported; ceiling stays `V_2025_11_25` |
| ssh-mcp extension | ssh_inline_push | Experimental, not spec | `notifications/ssh/output` | `src/infra/mcp/tool_router.rs`, `src/adapters/subscription/lane_bridge.rs` |

## Supporting formats

| Id | Title | Status/updates | Sections that matter | Where ssh-mcp touches it |
|---|---|---|---|---|
| JSON-RPC 2.0 | JSON-RPC | https://jsonrpc.org/specification | §5.1 error codes -32700, -32600, -32601, -32602, -32603, -32000..-32099; §6 batch | MCP envelopes and `render_tool_error` |
| [RFC 8259](https://www.rfc-editor.org/info/rfc8259) | JSON | STD 90 | Document syntax | serde_json |
| [RFC 9110](https://www.rfc-editor.org/info/rfc9110) | HTTP Semantics | STD 97 | Methods and status codes | axum transport |
| [RFC 9112](https://www.rfc-editor.org/info/rfc9112) | HTTP/1.1 | STD 99 | Message framing | axum transport |
| WHATWG HTML §9.2 | Server-sent events | Living standard | §9.2.4 Last-Event-ID | Streamable HTTP resume |
| [RFC 6570](https://www.rfc-editor.org/info/rfc6570) | URI Template | PS 2012; levels 1-4 | Form-style expansion | `{?cursor}` in `resource_templates.rs` |
| [RFC 3986](https://www.rfc-editor.org/info/rfc3986) | URI | STD 66 | URI syntax | Resource URI parsing |
| [RFC 3339](https://www.rfc-editor.org/info/rfc3339) | Timestamps | §5.6 | Date-time format | All timestamps |
| [RFC 4648](https://www.rfc-editor.org/info/rfc4648) | Base64 | §4 standard alphabet used by `bytes_b64` and `send_key`, §10 test vectors | Encoding | Inline payloads |
| [RFC 9562](https://www.rfc-editor.org/info/rfc9562) | UUID | §5.7 v7 | Identifier format | All ids |
| JSON Schema 2020-12 | Schema | Default dialect | Output schemas | schemars 1 |
| NDJSON 1.0.0 | Newline-delimited JSON | `application/x-ndjson` | One JSON value per line | `ssh-mcp-tail`, protocol tag `ssh-mcp-ndjson/1` |
| POSIX termios.h | Terminal I/O | IEEE 1003.1-2024; https://pubs.opengroup.org/onlinepubs/9799919799/basedefs/termios.h.html | Port settings | `src/adapters/serial/state.rs` |
| [RFC 2217](https://www.rfc-editor.org/info/rfc2217) | Telnet Com Port Control | Experimental; serial over network only, unused | Port control | No local call site |

## How ssh-mcp maps to the standards

- Transport and negotiation live in `src/adapters/ssh/internal/client.rs`:
  version exchange, packet layer, KEX and service request come from russh, not
  from a hand-written codec. `build_client_config` chooses algorithms and offers
  no host-certificate algorithm.
- Authentication is password, then key, then agent, statically dispatched in
  `src/adapters/ssh/internal/auth/chain.rs`. RFC 4252 publickey and password are
  the implemented methods; the agent uses `SSH_AUTH_SOCK` or the Windows named
  pipe.
- Host trust is TOFU against `SSH_MCP_KNOWN_HOSTS` in
  `src/adapters/ssh/internal/session.rs`, using the sshd(8) known_hosts format.
  A mismatch logs "possible MITM"; a host certificate is rejected.
- Channels, pty-req, shell/exec/subsystem, window-change, signal, exit-status,
  direct-tcpip and forwarded-tcpip are driven through russh in
  `src/adapters/ssh/russh_adapter.rs`; the PTY is fixed at `xterm` 80x24.
- SFTP speaks draft -02 version 3 over the `sftp` subsystem
  (`src/adapters/sftp/internal/sftp.rs`), with 32 KiB chunks and at most 10
  transfers per session. The posix-rename extension is probed in
  `src/adapters/rsync/sftp/probe.rs`.
- rsync uses remote-shell mode: `src/application/rsync_sync.rs` selects Wire or
  Sftp, and `src/adapters/rsync/wire/` carries the openrsync port. The local
  protocol is 32, the floor is 27, and the negotiated value is
  `min(local, remote)`; Wire needs remote >= 31. File digests are MD5 unseeded
  at protocol >= 30 and MD4 with the seed prepended below.
- MCP negotiation caps at `V_2025_11_25`; `server/discover` without initialize
  returns -32022 (`tests/v7_protocol_negotiation.rs`). The HTTP transport relies
  on the rmcp SDK default loopback `Host` allow-list. Whether the Origin header
  is validated is not established here: flag it to the security-lead instead of
  claiming either way.
- `ssh_inline_push` and `notifications/ssh/output` are ssh-mcp extensions, not
  spec.
- Base64 uses the RFC 4648 standard alphabet for `bytes_b64` and `send_key`;
  ids are UUIDv7; timestamps are RFC 3339; resource templates use RFC 6570
  form-style `{?cursor}`.

## Gaps versus current standards

- MCP 2026-07-28 is unsupported; the owner tracks it as an open item in
  `session.md`.
- rsync protocol 33 and xxhash negotiation are not implemented.
- The `session.rs` comment says "3.2.x / 3.4.x (protocol 31+)" although protocol
  32 started at 3.4.0.
- Keyboard-interactive (RFC 4256) and SSHFP (RFC 4255) are not used.
- Host certificates are rejected rather than validated.
- Agent forwarding (RFC 9987) is not implemented as far as the facts show.

## Not verified

- The TIA-232 edition.
- Section numbers inside RFC 4251, 4335, 4419, 5656, 6668, 8268, 8332, 8709,
  8731 and 9142; those rows cite the RFC without a section.
