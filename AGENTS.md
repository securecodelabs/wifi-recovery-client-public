# Development requirements

Implement fresh Rust code and tests from the agreed protocol. Existing projects are examples only; do not copy their source or history. Keep test credentials and private data out of the repository. Repository publication and pushes require user authorization; the initial public repository and v0.1.0 release were authorized on 2026-11-24.

Use the pinned toolchain and identical local/CI formatting, Clippy, complexity, test, build and security checks. Refactor complexity failures without blanket lint allowances or higher thresholds.

This project produces one CLI executable and no deployment assets. Releases require an explicit request. Remote test files belong only under /home/wifi-service/wifi-suite.

Ship and deploy direct executables. Do not add deployment container assets or publish images without explicit user authorization.

# Linux development environment

- On Windows, prefer WSL Containers (`wslc.exe`) for local Linux builds, tests, and isolated Linux tooling. Use this in place of a long-lived WSL distribution or Docker Desktop for these tasks.
- Use native Windows tooling for Windows builds and tests. Keep hardware-dependent validation on a supported target host when the required GPU or runtime is unavailable in local containers.
- If `wslc` is unavailable, fall back to an existing WSL distribution and mention the fallback. Also allow a fallback when explicitly requested or when a concrete `wslc` limitation prevents the task; explain the limitation.
- This preference covers local development and testing. It does not authorize publishing container images or changing deployment or release workflows.
