# Alacritty Config UI

A standalone desktop configuration editor for Alacritty. It visualizes supported Alacritty settings, previews themes and preserves the ownership of layered TOML configuration instead of flattening it.

## Current version

The v0.2.2 application uses **Tauri 2 + Rust** for desktop integration and TOML handling, and **React + TypeScript + Vite** for the UI. The frontend currently provides Themes, Appearance, Text, and Terminal panels, an embedded preview, and two application appearance modes. It reads an existing TOML config, finds available themes and system font families, and saves the supported settings through its native backend. Certain modeled fields are currently display-only; the next UI redesign is described separately.

The next-generation UI requirements are in the [approved PRD v1.2](docs/PRD.md). The final prototype has been approved for implementation (2026-12-30); planned features, optional onboarding and the 0.17.0 compatibility target are not claims about the current v0.2.2 release.

- [Download releases](https://github.com/dev2019zheng/alacritty-config-ui/releases)
- [Project documentation and development handoff](docs/README.md)

## Supported configuration

The native configuration model covers:
- `general.import`, `general.live_config_reload`
- `scrolling`, `cursor`, `selection`
- `font`, `window`, `colors`

The editor currently organizes the root, base and theme documents separately. Bundled and local preset themes can be copied to a custom theme. Install Alacritty and create or open a TOML configuration when testing real terminal behavior. The embedded terminal preview is a visual approximation, not an Alacritty process.

## Repository layout

- `src/App.tsx`, `src/styles.css` — React UI and styling.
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
npm run build
python3 scripts/release_metadata.py
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
```

For behavior changes also test through the Tauri app and a temporary Alacritty configuration. See [acceptance matrix](docs/ACCEPTANCE.md); the draft matrix describes the target for the redesign, not the current release status.

## Packaging and release

The versioned release workflow (v*.*.* tag) verifies the project and publishes:
- macOS: DMG and portable tar.gz.
- Windows: NSIS setup.exe, MSI and portable zip.
- Linux: AppImage, deb and portable tar.gz.
- Each artifact has a SHA256 checksum.

Pull requests and pushes to master run CI; platform package smoke checks run in parallel after verification. The separate rolling master workflow publishes its prerelease artifacts. Inspect the current workflow definitions for the exact behavior.

To package on the matching platform after prerequisites and dependencies are installed:

```bash
python3 scripts/generate_app_icon.py
# macOS:
bash scripts/package-macos-release.sh
# Linux:
bash scripts/package-linux-release.sh
```

On Windows use `pwsh -File scripts/package-windows-release.ps1` after generating the app icon with Python. Artifacts are written to `dist/upload/`. Every portable package includes the executable, bundled theme files and both license files; installed applications resolve themes through their runtime resources.

The macOS workflow accepts configured Apple certificate/signing and notary secrets. A build without Apple credentials is explicitly unsigned; a signed-only build is not notarized. Only claim signing/notarization when verified. See `.github/workflows/release-version.yml` and `scripts/package-macos-release.sh` for the names and supported options (never commit secret values).

## Contributing and handoff

Read [AGENTS.md](AGENTS.md) and [current handoff](docs/HANDOFF.md) before making changes. Any feature or workflow change must include the corresponding documentation and tests. Update the current files rather than adding conflicting stale copies; use Git history to inspect earlier versions.

## License

Dual licensed under [Apache-2.0](LICENSE-APACHE) OR [MIT](LICENSE-MIT), at your option.
