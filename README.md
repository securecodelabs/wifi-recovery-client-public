# WiFi recovery CLI

A Rust command-line client for HTTP contract v1 of `wifi-recovery-api`. It submits HC22000 pattern searches, monitors jobs and Linux/AMD resources, stops and resumes work, and exports verified results. There are no login or token commands and no full-screen TUI.

The product is one executable, `wifi-recovery-client` (Windows: `.exe`). There are no Docker files, images, installers or service definitions. Both Windows and Linux amd64 are supported. Download the Linux amd64 executable and checksum from [GitHub Releases](https://github.com/securecodelabs/wifi-recovery-client-public/releases); Windows users can build the same source with Cargo.

## Commands

Set `WIFI_RECOVERY_URL=http://server:8080`, or pass `--server` to any command.

```sh
wifi-recovery-client info
wifi-recovery-client info --watch
wifi-recovery-client pattern preview 'Home?d?d?d?d'
wifi-recovery-client submit input.hc22000 --pattern 'Home?d?d?d?d' --runtime 2h --limit 0
wifi-recovery-client jobs
wifi-recovery-client status JOB_ID
wifi-recovery-client watch JOB_ID
wifi-recovery-client stop JOB_ID
wifi-recovery-client resume JOB_ID
wifi-recovery-client result JOB_ID --output result.json
wifi-recovery-client delete JOB_ID --yes
```

`--json` produces unchanged API JSON; watches produce one JSON snapshot per line.
`--interval` sets polling seconds (0.1-3600, default 2). Compact job reports show
the first eight ID characters; `--details` and `--json` retain full UUIDs. An
unambiguous prefix of at least four characters can be used for job commands.
Lists fetch every page. `--details` and `--json` are separate, mutually exclusive modes.

Runtime accepts 0-86400 whole seconds or `s`, `m`, `h` suffixes (up to `24h`). Zero runtime/limit means unlimited. Input must be a regular file of 1 byte to 8 MiB; the server may configure a lower limit. `submit --request-id UUID` binds retries to the input and normalized settings; the server rejects different content or reuse after deletion. Submissions are not automatically retried. Stopping is explicit: Ctrl+C exits the local watch without stopping the server job. Failed polling also leaves server work unchanged.

Job status and watch output default to a compact report with the input, pattern,
percentage complete, recovered count, average candidates/s, active elapsed time,
estimated remaining search time and **latest batch candidate** as text. Incremental
lengths and configured limits remain visible. Estimates describe exhausting the
search range; a match can finish the job earlier. Estimated end times use the
client's local time zone with an explicit UTC offset, falling back to labelled UTC
when the local offset is unavailable.

```powershell
& $client status $job.id
& $client status $job.id --details
& $client status $job.id --json
```

`--details` includes exact counts, candidate hex, UTC timestamps, attempt timing,
resume diagnostics and, for watches, CPU/RAM/GPU resources. kH/s in this view is
PBKDF2 derivation throughput, a separate measurement from candidates/s. Compact
reports show resume information only for stopped, interrupted or limit-reached
jobs. Delayed updates suppress speed and completion estimates; an existing latest
candidate remains the last reported batch. Missing estimates display `Calculating...`.
JSON timestamps retain Unix milliseconds. Terminal control characters are escaped
in both human-readable modes. These presentation options do not change job state.

`result` also defaults to a readable report: recovered record count, network,
password and verification status for each match, plus available run time and
percentage tested. Run time covers the latest engine attempt, not cumulative job
time. Empty or partial results remain clearly identified by the job state and
recovered count. Passwords and network names use quoted, escaped UTF-8 text decoded
from their bytes; the surrounding quotes are not part of the password. Non-UTF-8
values are explicitly labelled hexadecimal instead of replacing their bytes.

```powershell
& $client result $job.id
& $client result $job.id --details
& $client result $job.id --json
```

For results, `--details` adds full identities, exact counts, available engine/device
information and password/SSID hex. `--json` retains the complete API result,
including raw hash records. `result --output result.json` always exports that full
JSON object, independently of the console view.

Results are checked for the requested job identity and verified password structure before display/export. Export creates a new file and refuses to overwrite an existing path. `--version`, `--help` and `--licenses` work without connecting to a server. License notices are embedded so distribution remains executable-only.

| Exit code | Meaning |
| --- | --- |
| 0 | Command completed, or watched job recovered |
| 1 | Connection, API, protocol or output-file error |
| 2 | Invalid command-line syntax |
| 10 | Watched job exhausted its candidates |
| 11 | Watched job stopped |
| 12 | Watched job reached a limit |
| 13 | Watched job failed |
| 14 | Watched job was interrupted |
| 130 | Local watch interrupted with Ctrl+C |

## Variable-length patterns

Build the updated client, API and engine to use incremental searches; the
existing published artifacts do not include this feature.

```sh
wifi-recovery-client pattern preview 'Home?d?d?d?d?d?d' --increment --increment-min 8 --increment-max 10
wifi-recovery-client submit input.hc22000 --pattern 'Home?d?d?d?d?d?d' --increment --increment-min 8 --increment-max 10 --runtime 2h
```

This tries `Home` plus four, five and six digits in ascending length order:
1,110,000 candidates in one job, sharing the attempt's runtime/candidate budget.
Preview reports per-length and total counts; status/watch display the range.
Resume continues across length boundaries using the original stored settings.

Bounds require `--increment` and must be ordered within 8–63 bytes. The minimum
defaults to 8 and the maximum to the pattern's length; a larger maximum is
capped there. Each shorter search uses a prefix of the supplied pattern,
including literal bytes. UTF-8 literals can be split at byte boundaries. The
pattern must reach the minimum length and never grows beyond its supplied
positions. Fixed-length commands retain their existing behavior.

## Build and test

```sh
cargo +1.93.0 fmt --all -- --check
cargo +1.93.0 clippy --locked --all-targets --all-features -- -D warnings
cargo +1.93.0 test --locked --all-targets --all-features
cargo +1.93.0 build --release --locked
```

The Rust harness uses real local HTTP exchanges and the compiled CLI. It covers commands, pagination, prefix ambiguity, JSON/NDJSON, error codes, safe exports and Linux Ctrl+C behavior. See [quality requirements](docs/quality.md) and [measured validation](docs/validation.md). Remote acceptance tests run both native executables under `/home/wifi-service/wifi-suite`; no global installation or container is used.

The [three-round review report](docs/review-20261124.md) records the fixes included in v0.1.1 and their regression results. See the [changelog](CHANGELOG.md) for release changes. Set `WIFI_TEST_CLIENT` to an absolute executable path when running `cargo test --locked --test http_cli` to validate that exact packaged binary; CI and releases use this mechanism.

Releases require an explicit user request. The manual workflow validates an existing source/version tag and publishes one selected platform's executable plus SHA-256 checksum. The first release, v0.1.0, publishes the locally tested Linux amd64 executable. Release notes identify the source revision and published asset checksum. Code is Apache-2.0; [dependency notices](THIRD_PARTY_NOTICES.md) cover third-party components.
