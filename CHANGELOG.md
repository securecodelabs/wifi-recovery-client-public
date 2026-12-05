# Changelog

## 0.6.0 — 2026-12-05

- Show compact preparation status/watch with entry and saving percentages, elapsed time and a final summary. Keep options/task identity once and retain JSON/details.
- Standardize the catalog filter as `--catalog-id`; remove `wordlists catalog --id` without an alias. Clarify preparation and polling options.

## 0.5.0 — 2026-12-04

- Add mutually exclusive `wordlists prepare --leet` and repeatable `--substitute FROM=TO` options.
- Show resolved mappings in preparation task and wordlist info output; retain complete metadata in JSON.

## 0.4.0 — 2026-12-04

- Accept raw PCAPNG/PCAP captures with explicit BSSID/SSID conversion options and compact conversion summaries.
- Keep source identity separate from retained HC22000, preserve explicit retries and existing v2 jobs.
- Add capture recovery, malformed-input, lifecycle and presentation regression coverage.

## 0.3.1 — 2026-12-03

- Validate and display results for up to 100,000 records, matching the engine/API.
- Allow result responses up to 128 MiB; retain the 32 MiB limit for other responses.
- Cover record boundaries and large verified HTTP responses in regression tests.

## 0.3.0 — 2026-12-03

- Move to clean HTTP contract v2 with no v1 routes, aliases or storage migration.
- Support explicit wordlist, mask, append and prepend modes, ordered mask files,
  custom character sets, bounded repetition, offsets and complete recovery tuning.
- Add immutable server wordlist versions, Lithuanian preparation and one library
  mutation at a time while recovery is idle; no dictionary uploads.
- Use exact decimal-string counters, validate resume checkpoints and retain
  immutable inputs across attempts. Keep compact status/watch/results and details/JSON.
- Validate the matched stack on Windows, Linux and RX 9060 XT with real recovery.

See [matched versions, breaking changes and validation](docs/v2-release.md).

## 0.2.0 — 2026-12-02

- Make status and watch reports compact by default, with readable durations, labelled local completion times and the latest batch candidate.
- Display recovered passwords and network names as quoted, escaped text decoded from their bytes; label non-UTF-8 values explicitly as hexadecimal.
- Add `--details` for full status and result diagnostics. Preserve complete API JSON with `--json` and result-file exports.
- Support explicit incremental pattern ranges in preview and submission, with range information in status and watch reports. The API and engine must also support incremental searches.
- Test all report modes against real local HTTP exchanges, including malformed results, safe exports, stale progress and terminal escaping.

HTTP contract v1 remains unchanged. This release publishes Windows and Linux amd64 executables with embedded license notices and SHA-256 checksums.

## 0.1.1 — 2026-11-24

- Require complete job responses and reject a UUID that differs from the requested job.
- Enforce 0-86400-second runtime limits and regular input files of 1 byte to 8 MiB before submission.
- Preserve HTTP status and useful messages for non-JSON error responses.
- Validate resource envelopes and result counts before display/export.
- Return normal error exits for malformed responses and closed output pipes, including license output.
- Run HTTP integration tests against the exact packaged executable in CI and releases; add protocol, boundary, output and regression tests.

The CLI continues to support HTTP contract v1 on Linux and Windows amd64. Releases select one platform's executable plus its SHA-256 checksum; this release selects Linux.

## 0.1.0 — 2026-11-24

Initial public release: submission, job control, resource/progress monitoring, result export, JSON/NDJSON and documented exit codes.
