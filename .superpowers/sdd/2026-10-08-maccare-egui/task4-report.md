# Task 4 implementation report

## RED / GREEN

- RED: `cargo test --test task4` failed to compile because the new `persistence` module did not exist. After the first implementation pass, two tests exposed noncanonical macOS temporary paths; the fixtures were corrected to preserve the no-symlink path policy.
- GREEN: `cargo test` passed 81 tests: 4 binary unit, 21 selected-folder, 11 Task 4, and 45 UI tests. New cases cover immediate `.app` enumeration, incomplete logical estimates without following links, whole-bundle confirmation and identity checks, exclusive Trash name collision, malformed plist sibling isolation, injected metrics, safe preference fallback, atomic save/reload, successful-only statistics, concurrent statistics writes, and compact controls.

## Safety and API boundaries

- App inventory starts only after a folder choice. Only immediate `.app` directories are candidates. The read-only logical byte estimator descends with a depth/entry bound and keeps only depth-bounded directory handles. Symlinks, changed directories, and device changes make estimates incomplete. No package interior is offered for removal.
- App cleanup freezes reviewed selections, checks root and bundle identities, requires separate confirmation, and uses the existing `SystemTrash` exclusive same-device rename, collision retry, destination check, and restore path. A different-device root is analysis only. Cleanup runs on a worker with cancellation and item outcomes; the review is invalidated after an attempt.
- Startup inventory reads documented LaunchAgent/Daemon directories through verified directory capabilities. Each malformed or unreadable plist is reported separately. Modern Login Items cannot be enumerated through Apple's public `SMAppService`; the screen directs users to System Settings > General > Login Items. Nothing is disabled or moved.
- `sysinfo` collects CPU after a second worker-thread sample, memory, and disk total/available. No process list, unsupported sensor, telemetry, or network client is used. Metrics are injectable for tests.
- Preferences and successful-operation history are local TOML under `~/Library/Application Support/MacCare`. Missing/corrupt/out-of-range preferences fall back without rewriting the source. Saves use a same-directory temporary file and rename. A process-wide mutex protects concurrent statistics updates; the privacy toggle prevents new history writes.

## Dependencies

Exact pins: `sysinfo 0.39.6` (MIT), `plist 1.10.1` (MIT), `serde 1.0.229` (MIT OR Apache-2.0), `toml 1.1.6` (MIT OR Apache-2.0). Licenses were checked in the downloaded crate manifests.

## Final commands

- `cargo test` — pass, 81/81.
- `cargo fmt --check` — pass.
- `cargo clippy --all-targets -- -D warnings` — pass.
- `git diff --check` — pass.

## Remaining limits

Logical size is an estimate and may be incomplete for unreadable content. Startup inventory intentionally excludes modern Login Items. Metrics unavailable on a machine show `Desteklenmiyor`. All fixture scans and mutations used temporary roots; no real user files were scanned or moved in tests.
