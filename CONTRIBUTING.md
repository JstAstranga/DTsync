# Contributing to DTSync

Thank you for helping improve **DTSync**!

## Strict Fair-Play & Legal Boundaries
Every contribution MUST adhere to these non-negotiable rules:
1. **1 Click = 1 Action on 1 Account**: never add bots, macros, OCR/pixel reading, input duplication, or automated gameplay loops.
2. **Real Hardware Only**: control happens strictly through official Google ADB and `scrcpy` on physical Android hardware.
3. **Zero Proprietary Game Assets**: never commit `.apk`, `.apks`, icons, fonts, sounds, or binary data extracted from DOFUS Touch.

## Development Workflow

```powershell
# Frontend tests + typecheck + singlefile bundle + DOM contract check
cd frontend
npm ci
npm test
npm run build

# Rust lint + unit tests
cd ..
cargo clippy --all-targets -- -D warnings
cargo test
```

## Pull Request Checklist
- Keep `I18N.fr`, `I18N.en`, and `I18N.es` in sync (verified automatically by `npm test`).
- Never introduce hardcoded user secrets, device serials, or pairing codes in logs.
- Add unit tests in `tests/unit_tests.rs` or `frontend/src/__tests__/` for every bugfix or feature.
