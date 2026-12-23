## What changes and why

## How it was checked

- [ ] `npm run lint`, `npm test`, `npm run strings`
- [ ] `cargo clippy --all-targets -- -D warnings` and `cargo test --lib` in `src-tauri`
- [ ] Interface changes: `npm run test:ui`, and the four reference screens still match [docs/VISUAL_SPEC.md](../docs/VISUAL_SPEC.md)
- [ ] New commands validate their input in Rust, and new tools have a risk level
