## Summary
- Describe the fix, improvement, or feature concisely.

## Ankama ToS / Fair-Play Checklist
- [ ] Zero input broadcasting, macros, automation, OCR, or memory reading.
- [ ] Strict 1-click = 1 user action on real Android hardware via ADB / scrcpy.
- [ ] No Ankama binary/asset redistribution or bundled APK secrets.

## Verification
- [ ] `cd frontend && npm test && npm run build` passes cleanly
- [ ] `cargo clippy --all-targets -- -D warnings` returns 0 warnings
- [ ] `cargo test` passes with 0 failures
