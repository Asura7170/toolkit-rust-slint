## Agent skills

### Issue tracker

Issues and specs live as markdown files under `.scratch/<feature-slug>/` in this repo. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: each of the five triage roles (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`) is its own label string. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## Toolchain (Phase 0, verified 2026-12-11)

Environment: Rust 1.100.1 (default toolchain MSVC), Visual Studio 18 + Windows SDK, OpenCode v2.5.1, Windows 11 (build 26300). Everything below lives in `%USERPROFILE%\.cargo\bin` (on PATH). Prefer these tools over ad-hoc alternatives; do not reinstall what is already here. When a new global tool is installed, append it to this section with version, purpose and smoke-test result in the same change.

### Slint MCP (project-local)

- Registered in the project `opencode.json` as remote server `slint` -> `http://127.0.0.1:9315/mcp` with `oauth: false`. It connects only while a Slint app or `slint-viewer` is running with `SLINT_MCP_PORT=9315`; otherwise `opencode mcp list` correctly shows it as failed.
- `slint-viewer` is installed with `--features mcp` (required; a plain `cargo install slint-viewer` has no MCP server). Verified 2026-12-11: viewer logs "Slint MCP server listening", `opencode mcp list` shows connected, and `list_windows` returned a handle through Code Mode.
- The cargo-built viewer has no headless backend (`SLINT_BACKEND=headless` fails with "headless backend requested but it is not available"); use the normal winit viewer on this desktop. For the real app: build with `SLINT_EMIT_DEBUG_INFO=1`, run with `SLINT_MCP_PORT=9315`, then drive it with the MCP tools (list_windows -> get_element_tree -> screenshot/click/type).
- Workflow: after every `.slint` edit run `slint-viewer --check <file>`; visually verify with `slint-viewer --screenshot` or the MCP `take_screenshot` before calling UI work done.

### Global Cargo tools

| Tool | Version | Use it for |
|---|---|---|
| `slint-viewer` (features: mcp) | 1.19.1 | Compile-check, screenshots, live preview, MCP host for standalone `.slint` files |
| `slint-lsp` | 1.19.1 | Diagnostics, hover, go-to-definition, formatting in editor/agent LSP |
| `cargo-nextest` | 0.9.152 | Default test runner (`cargo nextest run`) |
| `cargo-deny` | 0.22.3 | License/advisory/ban gates before packaging (MIT code, Apache-2.0 models/runtime) |
| `cargo-wix` | 0.3.9 | Windows MSI packaging (`cargo wix`) |
| `cargo-bloat` | 0.12.1 | Binary-size measurement on release candidates (small installer is a project goal) |
| `cargo-watch` | 8.5.3 | Bounded dev-loop re-check/rebuild; always stop it when done, never leave it running |
| `firecrawl-local` | 0.1.1 | Local Firecrawl CLI; prefer the global Firecrawl MCP for web research |

All versions above answered `--version` on 2026-12-11, and `slint-viewer --check` exited 0 on a probe component.

### Linux build environment (ticket 13, probed 2026-12-11)

- Probes on this Windows machine: `wsl --list --verbose` lists no installed distribution; `wsl --status` reports WSL1 is not an enabled component and "virtualization is not enabled on this machine", so WSL2 cannot run until it is enabled in firmware. `docker --version` and Podman are absent (and both would need that same virtualisation), and `act` is absent.
- Decision: the local Linux gate is `rustup target add x86_64-unknown-linux-gnu` (done, verified in `rustup target list --installed`) plus `cargo check --target x86_64-unknown-linux-gnu`. That is compile-only: this machine has no Linux linker or system libraries, so it proves the Linux target type-checks but does not link or run a binary.
- The linked-binary gate is CI: `.github/workflows/linux-build.yml` (YAML-validated locally with Python `yaml.safe_load`; `act` is unavailable, so the workflow itself has not been executed here) builds on `ubuntu-22.04`, runs `cargo check` for the linux target, then `cargo build --release` and prints `ldd` of the binary. That `ldd` output is also the empirical answer to the oar-ocr/ort static-Linux libc++ question, which `cargo check` cannot answer: until the workflow runs, whether the ort binary needs libc++ (or bundles ONNX Runtime dynamically) is UNVERIFIED.
- AppImage dependency strategy (packaging itself is ticket 15): build on the `ubuntu-22.04` runner so glibc stays at the 2.35 baseline; bundle every library `ldd` lists except the AppImage baseline set (glibc, libm, libdl, libpthread, libstdc++, libgcc_s) — notably the ONNX Runtime shared library if ort links it dynamically, libxkbcommon and any Wayland client libraries — via linuxdeploy/AppImage tooling, plus the `.desktop` file and icon. Do not bundle libc/libstdc++.
- Verification update (ticket 13): `cargo check --target x86_64-unknown-linux-gnu` passes on this machine (no warnings) using a local-only shim: zig 0.17.1 `zig cc -target x86_64-linux-gnu` wrapped as `x86_64-linux-gnu-gcc`, CMake for aws-lc-sys, `PKG_CONFIG_ALLOW_CROSS=1` and a stub `pkg-config` answering fontconfig probes (this machine has no Linux fontconfig library, so the local gate proves the Linux target type-checks, not that it links). The shim lives outside the repo and is not committed. Whether the linked ort binary needs libc++ (or links ONNX Runtime dynamically) is still answered only by the CI build's `ldd` step, which has not run yet.
