# WiFi recovery CLI

Version **0.6.0**. See the [matched v2 releases, examples and upgrade procedure](docs/v2-release.md).

A Rust command-line client for HTTP contract v2 of `wifi-recovery-api`. It submits explicit PCAPNG/PCAP/HC22000 wordlist, mask, append and prepend searches, monitors jobs and Linux/AMD resources, stops and resumes work, and exports verified results. There are no login or token commands and no full-screen TUI.

The product is one executable, `wifi-recovery-client` (Windows: `.exe`). There are no Docker files, images, installers or service definitions. Download the Windows or Linux amd64 executable and checksum from [GitHub Releases](https://github.com/securecodelabs/wifi-recovery-client-public/releases), or build the same source with Cargo.

## Commands

Set `WIFI_RECOVERY_URL=http://server:8080`, or pass `--server` to any command.

```sh
wifi-recovery-client info
wifi-recovery-client info --watch
wifi-recovery-client preview --input capture.pcapng --mode mask --mask 'Home?d?d?d?d'
wifi-recovery-client submit input.hc22000 --mode mask --mask 'Home?d?d?d?d' --time-limit 2h --candidate-limit 0
wifi-recovery-client jobs
wifi-recovery-client status JOB_ID
wifi-recovery-client watch JOB_ID
wifi-recovery-client stop JOB_ID
wifi-recovery-client resume JOB_ID
wifi-recovery-client result JOB_ID --results-file result.json
wifi-recovery-client delete JOB_ID --yes
```

`--json` produces unchanged API JSON; watches produce one JSON snapshot per line.
`--poll-interval` sets polling seconds (0.1-3600, default 2). Compact job reports show
the first eight ID characters; `--details` and `--json` retain full UUIDs. An
unambiguous prefix of at least four characters can be used for job commands.
Lists fetch every page. `--details` and `--json` are separate, mutually exclusive modes.

Time limits accept nonnegative whole seconds or `s`, `m`, `h` suffixes through 100 years. Zero runtime/limit means unlimited. Input must be a nonempty regular file. Capture uploads default to 64 MiB (maximum 256 MiB); direct/generated HC22000 stays bounded at 8 MiB. The server may configure lower limits. `submit --request-id UUID` binds retries to the input and normalized settings; the server rejects different content or reuse after deletion. Submissions are not automatically retried. Stopping is explicit: Ctrl+C exits the local watch without stopping the server job. Failed polling also leaves server work unchanged.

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
V2 u64 timestamps, counts, sizes and offsets are decimal strings; timestamps represent Unix milliseconds. Terminal control characters are escaped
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
including raw hash records. `result --results-file result.json` always exports that full
JSON object, independently of the console view.

Results support the engine's 100,000-record ceiling, including partial recovery.
Result responses are bounded at 128 MiB; other responses remain bounded at 32 MiB.
The independent input upload byte limit still applies.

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

## Direct capture upload

API 0.3.0 and client 0.4.0 accept PCAPNG, PCAP and HC22000 through the same
submit/preview commands. Deployment 0.2.0 installs the checksum-pinned converter
0.4.0 and validates a synthetic capture before activation. Existing v2 job data
remains usable; no storage migration is needed. The client preview flag is now
`--input FILE`; the former `--hashes` flag has no alias. The standalone engine
continues using `--hashes`.

```powershell
& $client preview --input '.\capture.pcapng' --mode append --wordlist-id $wordlistId --mask '?d{0,4}'
$requestId = [guid]::NewGuid().ToString()
$job = & $client --json submit '.\capture.pcapng' --request-id $requestId --mode append --wordlist-id $wordlistId --mask '?d{0,4}' | ConvertFrom-Json
& $client watch $job.id
& $client result $job.id
```

Optional `--bssid MAC` selects an AP. `--ssid TEXT` or `--ssid-hex HEX` overrides
that AP's SSID; either requires BSSID and 1–32 bytes. Text is UTF-8. These options
require capture input. No filter converts all eligible records. Conversion
supports the converter's RSN-PSK EAPOL subset; direct HC22000 retains the engine's
broader PMKID/EAPOL/FT support.

Captures default to 64 MiB (operator ceiling 256 MiB); direct/generated HC22000
remains capped at 8 MiB and 100,000 unique records. Lower operator limits apply.
Upload and conversion each have a separate 60-second deadline. Recovery budgets
start later and do not limit conversion. Preview shows candidates and a compact
conversion summary; `--details`/`--json` preserve complete normalized metadata.

Only generated HC22000 is retained for recovery/resume. Original upload checksum,
size and display filename remain job metadata; raw captures/reports are temporary.
Keep the local capture. Repeat an uncertain submission with the same request ID,
bytes and options; submissions are not automatically retried. Captures that yield
the same hashes still have distinct upload identity.

## Variable-length patterns

Compact masks work on both `preview` and `submit`, and inside mask files:

```sh
wifi-recovery-client preview --mode append --wordlist-id WORDLIST_ID --mask '?d{0,4}'
wifi-recovery-client submit input.hc22000 --mode append --wordlist-id WORDLIST_ID --mask '?d{0,4}'
wifi-recovery-client preview --mode mask --mask '?H{10}'
```

`{n}` repeats the preceding charset exactly; `{min,max}` uses every length in the
inclusive range, including zero and leading zeros. `?d{0,4}` gives 11,111 raw
positions per word; use `--mode prepend` for prefixes. Bounds must be 0â€“63, and
the final password must be 8â€“63 bytes. Built-in and custom charset tokens support
repetition; literals do not. `?{` and `?}` escape literal braces. Each source
expands by total length, then left-to-right counts for ties, then rightmost
position fastest. Limits: 10,000 expanded masks and a 64-bit total keyspace.
Do not combine repetition with `--increment`. This notation is a wifi-gpu
extension, not Hashcat syntax. Use matched v2 engine/API/client builds.

Use the matched v2 API and engine for incremental searches.

```sh
wifi-recovery-client preview --mode mask --mask 'Home?d?d?d?d?d?d' --increment --increment-min 8 --increment-max 10
wifi-recovery-client submit input.hc22000 --mode mask --mask 'Home?d?d?d?d?d?d' --increment --increment-min 8 --increment-max 10 --time-limit 2h
```

This tries `Home` plus four, five and six digits in ascending length order:
1,110,000 candidates in one job, sharing the attempt's runtime/candidate budget.
Preview reports raw/valid counts and resolved ranges; status/watch display those ranges.
Resume continues across length boundaries using the original stored settings.

Bounds require `--increment` and must be ordered within 8â€“63 bytes (0â€“63 for hybrids). The minimum
defaults to 8 and the maximum to the pattern's length; a larger maximum is
capped there. Each shorter search uses a prefix of the supplied pattern,
including literal bytes. UTF-8 literals can be split at byte boundaries. The
pattern must reach the minimum length and never grows beyond its supplied
positions. Fixed-length commands retain their existing behavior.

## Wordlists and complete recovery options

Use matched v2 API/engine binaries. Existing v2 storage is retained; only a first v1-to-v2 transition requires fresh storage. Old aliases and v1 interfaces are rejected. Standalone helper formats remain independently versioned.

```sh
wifi-recovery-client wordlists catalog
wifi-recovery-client wordlists catalog --catalog-id libreoffice-lt
wifi-recovery-client wordlists download --catalog-id libreoffice-lt
wifi-recovery-client wordlists task --watch
wifi-recovery-client wordlists prepare --catalog-id libreoffice-lt --case original,capitalize --transliteration both
wifi-recovery-client wordlists task --watch
wifi-recovery-client wordlists list
wifi-recovery-client wordlists info WORDLIST_ID
wifi-recovery-client preview --mode append --wordlist-id WORDLIST_ID --mask '?d?d?d?d' --increment --increment-min 0 --increment-max 4
wifi-recovery-client submit input.hc22000 --mode append --wordlist-id WORDLIST_ID --mask '?d?d?d?d' --increment --increment-min 0 --increment-max 4
```

Preparation returns a registered version; use its ID directly. For other catalog sources use `wordlists unpack --catalog-id ID`, `wordlists files --catalog-id ID`, then `wordlists register --catalog-id ID --file RELATIVE_NAME --wordlist-format text`. Hex-encoded lists use `hex`. `wordlists delete ID --yes` rejects retained versions. Stop/restart does not release job references; explicit job deletion does. `wordlists cancel TASK_ID` cancels the current operation. Ctrl+C only detaches task watching.

Preparation options: use `--leet` for the fixed mappings
`a/A=4`, `e/E=3`, `i/I=1`, `o/O=0`, `s/S=5`, `t/T=7`, or repeat
`--substitute 'o=0' --substitute 'a=4'` for custom case-sensitive mappings.
These options are mutually exclusive. Plain forms after casing/transliteration are retained alongside one
combined variant; there is no expansion of all partial combinations.
Casing/transliteration happen first. Task `--details` and wordlist info display the mappings, and JSON
retains the manifest's canonical mapping list. The resulting ID works with the
existing `--mode wordlist`, `append` and `prepend` commands, including `?d{0,4}`.
Use helper 0.9.0 and API 0.4.0 or newer for these options.

`--case` accepts ordered comma-separated or repeated choices without duplicates.
`--transliteration original` keeps native spelling, `ascii` keeps Lithuanian ASCII
spellings, and `both` keeps both; unsupported non-ASCII variants are skipped in
ASCII mode. `--max-word-bytes N` is an optional positive UTF-8 byte limit after
transformation; zero is invalid. Omitting it adds no preparation length cap.
Server disk/output limits and final recovery password-length rules still apply.

Preparation status and watch print the selected options and task ID once, then
completed-entry percentage, expanded forms and elapsed time. Entries vary in cost,
so the percentage is not a time estimate. Saving has a separate byte percentage;
finalization remains running until the API confirms completion. The final summary
shows unique words, size and the reusable wordlist ID. Short phases may be missed
between polls. Missing totals stay count-only; failed/cancelled tasks never display
a success summary. Other task views are unchanged.

`--json` emits complete snapshots every poll; `--details` retains diagnostic output.
`--poll-interval` controls seconds between completed watch requests (default 2,
range 0.1–3600), separately from engine `--progress-interval`. For quieter long runs:

```sh
wifi-recovery-client --poll-interval 30 wordlists task --watch
```

This also delays completion detection. Ctrl+C or a lost connection only detaches
watch; use `wordlists cancel TASK_ID` to cancel the server operation. The catalog
filter is `--catalog-id`; the former `wordlists catalog --id` spelling is rejected.

```powershell
& $client wordlists prepare --catalog-id libreoffice-lt --case original,capitalize --transliteration both --leet
& $client wordlists task --watch
```

One library operation is allowed only with recovery idle. It rejects new admissions/resumes, previews and library-dependent reads as busy. Status/results and task cancellation stay available. There are no wordlist uploads. Custom local imports use the helper with API/workers stopped.

Applicable recovery options on both `preview` and `submit`: ordered repeatable `--wordlist-id`, `--mask`, `--mask-file`; `--wordlist-format`; `--charset1` through `--charset4`; increment bounds; `--candidate-offset`, `--candidate-limit`, `--time-limit`; `--nonce-error-corrections`; `--backend`, `--device-index`, `--cpu-threads`, `--batch-size`, `--workgroup-size`, `--pbkdf2-chunk-size`, `--kernel-file`, `--allow-software-vulkan[=true|false]`, and `--progress-interval`. `preview --input FILE` also validates input. Mask/kernel uploads are limited to 1 MiB each, subject to lower server limits.

Use `resume JOB_ID` with optional execution/budget overrides. Inputs, source order, masks, character sets, nonce policy and kernel content remain immutable. Each attempt saves its actual settings. Backend changes clear inapplicable prior tuning. `--details` includes accepted settings and attempt settings. Standalone engine diagnostics/benchmarks are not remote commands. See the [API option mapping](https://github.com/securecodelabs/wifi-recovery-api-public/blob/main/docs/contract.md).

Hybrid increment bounds describe mask bytes; minimum 0 includes the original word, minimum 1 is the default. Maximum defaults to each supplied mask length. `?d?d?d?d` with 0â€“4 produces 11,111 raw positions per word, including leading zeros. Word length is filtered only after combination (8â€“63 password bytes). Raw positions and actual tested candidates are separate; offsets never inflate completed work.

## Build and test

```sh
cargo +1.93.0 fmt --all -- --check
cargo +1.93.0 clippy --locked --all-targets --all-features -- -D warnings
cargo +1.93.0 test --locked --all-targets --all-features
cargo +1.93.0 build --release --locked
```

The Rust harness uses real local HTTP exchanges and the compiled CLI. It covers commands, pagination, prefix ambiguity, JSON/NDJSON, error codes, safe exports and Linux Ctrl+C behavior. See [quality requirements](docs/quality.md) and [measured validation](docs/validation.md). Remote acceptance tests run both native executables under `/home/wifi-service/wifi-suite`; no global installation or container is used.

The [three-round review report](docs/review-20261124.md) records the fixes included in v0.1.1 and their regression results. See the [changelog](CHANGELOG.md) for release changes. Set `WIFI_TEST_CLIENT` to an absolute executable path when running `cargo test --locked --test http_cli` to validate that exact packaged binary; CI and releases use this mechanism.

Releases require an explicit user request. The manual workflow validates an existing source/version tag and builds and tests both Linux and Windows amd64 executables, then publishes them together with their SHA-256 checksums. The first release, v0.1.0, publishes the locally tested Linux amd64 executable. Release notes identify the source revision and published asset checksum. Code is Apache-2.0; [dependency notices](THIRD_PARTY_NOTICES.md) cover third-party components.
