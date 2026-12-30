# Repository development guide

## Start here

- Read [README.md](README.md), [docs/README.md](docs/README.md), and [docs/HANDOFF.md](docs/HANDOFF.md).
- The UI redesign scope is [docs/PRD.md](docs/PRD.md). Do not claim planned functionality is current; after the maintainer approves scope, complete revised design review before implementing. Follow [design system](docs/DESIGN_SYSTEM.md), [acceptance matrix](docs/ACCEPTANCE.md) and [implementation plan](docs/IMPLEMENTATION_PLAN.md).
- Check current git branch, status, and upstream commit. Preserve unrelated work. Use scoped feature branches or worktrees for parallel tasks; coordinate shared files, DTOs and tokens before editing. Direct pushes/merges/releases are only performed with the maintainer's authorization.

## Product and data invariants

- Keep Root/Base/Theme ownership and preserve unknown TOML entries, comments and additional import order; never flatten or silently move user data. Do not write real user configs during testing. Use temporary fixtures and actual round-trip tests.
- Keep `vendor/alacritty-theme` as a Git submodule. Do not flatten it. Bundled theme discovery must retain runtime resource / adjacent executable / macOS bundle paths and local development fallback.
- Keep dual licensing (Apache-2.0 OR MIT) and both root license files; ensure every portable/package distribution includes the expected theme assets and licenses.
- Do not treat legacy egui source as the active app. Native Tauri commands are authoritative for actual file I/O; browser mock is development only and must not masquerade as production success.
- New UI components must consume the shared semantic light/dark tokens. No duplicate styling systems, fake controls, hidden write side effects, or unfinished features presented as complete.

## Verification and packaging

Run the verification commands listed in README.md; run matching platform packaging commands if packaging changes. For configuration or native UI changes, verify a real Tauri window and isolated Alacritty file fixtures. Provide test commands, real observations and screenshots where useful. Record unavailable environments and tests as Not run/Blocked, not passed.

Never claim a release is signed/notarized without evidence. Preserve recursive submodule checkout, portable themes/licenses, and platform packaging invariants. Current release/workflow source is authoritative.

## Documentation and handoff

- Every PR changing functionality, UI, data contracts, commands or packaging must update the relevant active documents and docs/HANDOFF.md in the same PR.
- Follow [docs/README.md](docs/README.md) as the documentation standard. Requirements, design, acceptance and task IDs are canonical; retire outdated active descriptions by updating them in place (history in Git).
- Document planned versus implemented behavior clearly. Update task status and record acceptance IDs, branch/commit, exact tests, evidence, known blockers, and next action. Do not mark items done if only a mock, build or unverified screenshot passed.
- Never commit secrets, authentication codes, personal config files, or raw sensitive logs.
