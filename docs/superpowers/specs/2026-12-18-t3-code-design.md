# T3 Code threads in the taskbar — design

Date: 2026-12-18. Approved by the requester in conversation.

## Intent

The requester runs agents in T3 Code and wants its threads in the same taskbar spot as the Orca chats: live status, Windows notices, replies, without opening T3 to check.

## What it does

- One counter for both sources: "1 esperando você · 3 rodando · 2 terminaram".
- One panel list; each row carries a "T3" or "Orca" tag, then project, branch, time and last message. A waiting thread shows its question.
- Reply from the panel when the thread waits on exactly one question. Permission requests, several questions at once and secret/link cards show "Responda no T3": the T3 command refuses or cannot answer those.
- Clicking a T3 row opens that thread through `t3code://threads/<environment>/<thread>`.
- Notices when a thread waits, finishes or fails. Failed threads sit under "Terminou", marked "falhou".
- Left out: subagent threads, archived or deleted threads, interrupted runs, finished threads already visited or settled in T3.
- "T3 Code" has its own switch in the right-click menu (`[show] t3`).

## Approaches

1. **Read T3's local database, reply through the `t3` command (chosen).** Every project in one ~1 ms read-only query; writes stay on the supported path.
2. **Only the `t3` command.** Supported, but `thread list` covers one project per call at ~0.7 s each, every 3 seconds.
3. **T3's server API.** Live push, but needs pairing and a stored credential.

## Constraints

- The database is internal to T3. Open it read-only, per poll, so T3 can compact or replace it. After three failed reads in a row the T3 rows disappear; everything else keeps working.
- The database keeps "running" after T3 closes. Active threads count only while the server address in `server-runtime.json` accepts a connection.
- No T3 installed means no T3 rows and no errors. Orca missing must not affect T3.
- Reply text goes through stdin, never through the `.cmd` command line.

## Non-goals

Threads from linked T3 environments on other machines, starting threads, approving permissions from the panel.
