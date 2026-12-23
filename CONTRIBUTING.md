# Contributing

Bug reports, ideas and pull requests are welcome. Please open an issue before starting something large.

The repository has no open-source licence yet (see [README](README.md#licence)). By opening a pull request you agree that your contribution may be used in NEXUS.

## Set up

Windows 10 or 11, [Node.js 22 or later](https://nodejs.org), [Rust](https://rustup.rs) with the MSVC toolchain, and Visual Studio Build Tools with "Desktop development with C++".

```powershell
npm ci
npx tauri dev
```

To keep a development copy away from your real data, set a separate data folder first:

```powershell
$env:NEXUS_DATA_DIR = "$PWD\.dev-data.local"
```

## Checks

| Command | What it covers |
|---|---|
| `npm run lint`, `npm run typecheck` | Interface code |
| `npm test` | Interface units, including Markdown safety |
| `npm run strings` | Every text has a French translation |
| `npm run test:ui` | Interactions, WCAG checks (axe) and 14 window sizes. Needs `npm run dev` in another terminal |
| `cargo clippy --all-targets -- -D warnings`, `cargo test --lib` | Core, run in `src-tauri` |
| `npm run package` | Installer, executable, portable archive, checksums |

## Rules of the house

- The interface never gets authority. Files, processes, keys and network access belong in Rust behind a validated command.
- A reading that is not available is `None` and shows as unavailable. Never substitute a plausible number.
- Model output is untrusted. A new tool needs a schema, a risk level and a test.
- Never edit a database migration that has shipped. Add a new one.
- The four main screens follow [docs/VISUAL_SPEC.md](docs/VISUAL_SPEC.md).
