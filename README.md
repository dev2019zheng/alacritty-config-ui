# Alacritty Config UI

A standalone desktop configuration editor for Alacritty. It visualizes supported Alacritty settings, previews themes and preserves the ownership of layered TOML configuration instead of flattening it.

## Current version

The stable release baseline is v0.2.2. The v1.2 redesign and v1.3 Config Doctor, automatic terminal light/dark themes and Profiles (including the permanent Default entry) are merged into upstream master in **Tauri 2 + Rust / React + TypeScript + Vite**. The v1.3 rolling prerelease (master-latest) was published for merge `ad01ee0a50ebb9826989ad434a897306fa3d14e0`; this mutable prerelease is not a stable release or a fully certified cross-platform build. See [current handoff](docs/HANDOFF.md) and [R6 evidence](docs/evidence/v1.3-r6.md). UI: six pages, light/dark application appearance, English/Simplified Chinese, optional five-step Driver.js onboarding and shared modeled appearance preview.

The [v1.4 approved PRD](docs/PRD.md) was confirmed on 2027-01-02; Native Preview Lab + Font Doctor, Theme Studio, Shortcut Studio and Smart Hints are delivered in stages. This P0 topic branch implements Native Preview Lab and Font Doctor; Theme Studio, Shortcut Studio and Smart Hints are not yet implemented. P0 native and cross-platform acceptance is ongoing; this branch is not a shipped release. The docs-only freeze retains 123 existing and 68 new acceptance IDs (191 total). The [verification ledger](docs/VERIFICATION.md) separates real scoped native evidence from unfinished full acceptance. All 38 new v1.3 full acceptance items and 68 v1.4 items remain Not run. Opening the docs PR does not publish; merging it to master will trigger the existing rolling publication workflow, even without new functionality.

- [Download releases](https://github.com/dev2019zheng/alacritty-config-ui/releases)
- [Project documentation and development handoff](docs/README.md)

## Supported configuration

The redesigned configuration model and editor include:

- `general.import`, `general.live_config_reload`, paths and backups; layered and single-file configurations.
- `scrolling`, `cursor` (shape, blinking, Vi mode, blink interval/timeout), `selection`, keyboard/mouse bindings and mouse hide-on-typing.
- Four actual font faces, size, box-drawing and offsets; window padding, opacity, decoration, blur, title, startup dimensions/mode/level and resize increments.
- Primary, normal/bright/dim ANSI, cursor/selection/Vi/search colors and transparent background options.
- Native theme catalog, version/platform capability detection, font-kit family/style discovery and read-only IPC comparison on supported Unix versions.
- v1.3: Config Doctor reads and diagnoses imports, stages a narrowly reviewed repair, and prepares isolated YAML migration with a real Alacritty CLI. Static diagnostics are limited to the implemented rules, not a comprehensive schema validator.
- v1.3: automatic terminal colors follow an actual supported OS appearance signal, using separately saved Light/Dark snapshots and an exclusively managed active file. Strict mode is the default: after first setting up the managed import, fully restart the affected Alacritty process once so it watches the new file. An explicitly opted-in compatibility mode instead notifies verified writable Root via modification-time only after actual managed active-color changes (no Root content/inode/permissions change and no write IPC). Targeted R6 native Linux X11 Alacritty 0.17 checks verified both reload strategies in real named windows via read-only IPC, not rendered pixels; other platform and full scenarios remain unverified. Writing the disk palette alone does not prove a running terminal changed. If the Linux XDG Settings portal is missing or has no preference, the feature does not guess. Startup/tray are separate opt-ins; disable login startup before removing a portable installer or manually deleting the app.
- v1.3: Profiles provide an undeletable Default entry, independent or shared configurations, explicit launch and portable directory import/export. Default discovers native `.toml` then `.yml`; without a file it displays the editor's modeled default subset and does not create a configuration until explicitly confirmed. Native built-in values and all cross-platform launch cases still require validation. Environment values are excluded from portable export by default; review other possible secrets before sharing.

Theme selection previews without disk writes. Apply stages a change; explicit Save writes, and Save from a selected theme applies and saves in one action (preset copies require confirmation). Unedited TOML fields and imports should be preserved; backups and conflict checks run before actual saves. The embedded and detached preview simulate appearance, not a running Alacritty process. Compatibility targets 0.17.0, 0.16.1 and 0.15.1; actual native and platform verification remains in progress.

## Repository layout

- `src/App.tsx`, `src/pages/`, `src/ui/`, `src/styles.css` — six React pages, shared components, theme tokens and onboarding.
- `src/store/config.ts`, `src/lib/commands.ts`, `src/types/config.ts` — frontend state, command adapter, configuration data types.
- `src-tauri/src/commands/`, `config_graph/`, `config_types/`, `theme_catalog/` — native commands, layered TOML, supported fields and theme discovery.
- `src-egui-legacy/` — historical egui implementation, reference only; not the current app.
- `vendor/alacritty-theme` — official [theme catalog](https://github.com/alacritty/alacritty-theme), maintained as a Git submodule.
- `scripts/` and `.github/workflows/` — packaging and CI.
- `docs/` — requirements, design, acceptance, development plan and handoff.

## Clone and run

Install Node.js (CI uses Node 22), the stable Rust toolchain, the platform's [Tauri prerequisites](https://tauri.app/start/prerequisites/), and Alacritty for real terminal testing.

```bash
git clone --recurse-submodules https://github.com/dev2019zheng/alacritty-config-ui.git
cd alacritty-config-ui
npm ci
npm run tauri dev
```

If already cloned without submodules: `git submodule update --init --recursive`.

The native window uses the Rust backend, file chooser and real filesystem. `npm run dev` starts the browser-only development preview with a mock adapter on port 1420. It is useful for frontend work but does not prove actual configuration writes or native behavior.

For Linux the CI installs GTK 3 / WebKit2GTK 4.1 / libayatana-appindicator3 / librsvg2 development packages and patchelf. Real desktop execution requires a working display environment.

## Verification

Run the current CI checks from the repository root:

```bash
npm ci
npm run typecheck
npm test
npm run build
python3 scripts/release_metadata.py
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
```

If desktop development dependencies are unavailable, the independent core harness executes the same Rust configuration modules and real temporary-file fixtures without compiling Tauri:

```bash
cargo test --locked --manifest-path tests/native-core/Cargo.toml
cargo clippy --locked --manifest-path tests/native-core/Cargo.toml --all-targets -- -D warnings
```

With an actual Alacritty binary, the optional parser smoke test creates a temporary native-editor TOML and invokes the real CLI without writing to user files:

```bash
cargo run --locked --manifest-path tests/native-core/Cargo.toml --example check_alacritty_parser -- /path/to/alacritty
```

This is not a substitute for the full application test. For behavior changes also test through the Tauri app and a temporary Alacritty configuration. [Linux native smoke test](tests/native-smoke/README.md) uses the dedicated PR CI workflow to exercise the actual Tauri production binary, theme save/reload and a real isolated 0.17 IPC process, v1.3 profile/Doctor operations and real XDG Settings portal color changes. The workflow is separate from publishing; its existence does not mean a run passed. See [acceptance matrix](docs/ACCEPTANCE.md); the matrix describes the approved target; check actual completed tests and blockers in the handoff. The browser-only development build is explicitly labeled and provides no real filesystem or native IPC writes. A production build outside Tauri does not fall back to simulated save.

## Packaging and release

The versioned release workflow (v*.*.* tag) verifies the project and publishes:
- macOS: DMG and portable tar.gz.
- Windows: NSIS setup.exe, MSI and portable zip.
- Linux: AppImage, deb and portable tar.gz.
- Each artifact has a SHA256 checksum.

Pull requests and pushes to master run CI; platform package smoke checks run in parallel after verification. The separate rolling master workflow publishes its prerelease artifacts. Inspect the current workflow definitions for the exact behavior. Linux automatic appearance requires a functioning host Settings portal and desktop backend. The native smoke uses a private session bus and fixture HOME with a real GTK portal; an unavailable backend cannot count as an OS transition pass.

To package on the matching platform after prerequisites and dependencies are installed:

```bash
python3 scripts/generate_app_icon.py
# macOS:
bash scripts/package-macos-release.sh
# Linux:
bash scripts/package-linux-release.sh
```

On Windows use `pwsh -File scripts/package-windows-release.ps1` after generating the app icon with Python. Artifacts are written to `dist/upload/`. Every portable package includes the executable, bundled theme files, both repository license files and the bundled Driver.js MIT license; installed applications resolve themes through their runtime resources.

The macOS workflow accepts configured Apple certificate/signing and notary secrets. A build without Apple credentials is explicitly unsigned; a signed-only build is not notarized. Only claim signing/notarization when verified. See `.github/workflows/release-version.yml` and `scripts/package-macos-release.sh` for the names and supported options (never commit secret values).

## Contributing and handoff

Read [AGENTS.md](AGENTS.md) and [current handoff](docs/HANDOFF.md) before making changes. Any feature or workflow change must include the corresponding documentation and tests. Update the current files rather than adding conflicting stale copies; use Git history to inspect earlier versions.

## License

Dual licensed under [Apache-2.0](LICENSE-APACHE) OR [MIT](LICENSE-MIT), at your option.
