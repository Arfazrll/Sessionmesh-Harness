## Summary
-

## Verification
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `pnpm -r build && pnpm -r typecheck && pnpm -r test`
- [ ] `node --test tests/browser/scenario-a.test.mjs`
- [ ] No secrets, cookies, or auto-submit hacks introduced
