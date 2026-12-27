# Contributing

Bug reports, ideas and pull requests are welcome. Please open an issue before starting something large.

NEXUS is [MIT-licensed](LICENSE). By opening a pull request you agree that your contribution is published under the same licence.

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
| `npm run test:ui` | Interactions, WCAG checks (axe), and the layout at many window sizes, zoom levels, text and icon sizes. Needs `npm run dev` in another terminal. `ONLY=use`, `ONLY=axe` or `ONLY=layout` runs one part |
| `node scripts/test-actions.mjs <NEXUS.exe> --safe` | The actions of the assistant in the real program, with a stand-in model and data of its own |
| `node scripts/test-setup.mjs <NEXUS.exe>` | The first minutes of a new user, calendars, plugins and languages in the real program, with a real model |
| `cargo clippy --all-targets -- -D warnings`, `cargo test --lib` | Core, run in `src-tauri` |
| `npm run package` | Installer, executable, portable archive, checksums |

## Rules of the house

- The interface never gets authority. Files, processes, keys and network access belong in Rust behind a validated command.
- A reading that is not available is `None` and shows as unavailable. Never substitute a plausible number.
- Model output is untrusted. A new tool needs a schema, a risk level and a test.
- Never edit a database migration that has shipped. Add a new one.
- Texts of the interface are written in English inside `t('…')`. `node scripts/strings.mjs --write` updates the list, `src/lib/fr.ts` holds the French, and `languages/*.tsv` the others.
- The four main screens follow [docs/VISUAL_SPEC.md](docs/VISUAL_SPEC.md).

## Languages

You need not know the program to improve a language. In NEXUS open *Settings, General, Correct texts*, change what sounds wrong, press *Save as file*, and attach the file to an issue. The workflow *Languages* translates new texts with a free model, and texts written by people always stay. `python scripts/translate.py merge <folder>` puts its results into `languages`. `languages/common.txt` holds the most visible words of the bigger languages, one line for each language, and goes before the machine. A line may end earlier than the first one. `languages/hints.txt` explains short words such as “Free” to the translator.
