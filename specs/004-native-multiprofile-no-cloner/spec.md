# Feature Specification: Native Multi-Profile Architecture (Zero APK Cloner)

**Feature Branch**: `004-native-multiprofile-no-cloner`
**Created**: 2026-12-13
**Status**: Approved
**Supersedes**: Cloner-specific requirements (`FR-003`, `FR-004`, and clone/OAuth-clone parts of `FR-008`) in `specs/001-mobile-hardware-reliability/spec.md`

## Architectural Decision

DTSync removes all local APK cloning, AXML/`resources.arsc` patching, APK re-signing, OAuth clone routing, and bundled Java/JAR runtime dependencies (`tools/jre/`, `APKEditor.jar`, `uber-apk-signer.jar`). Multi-account play runs strictly the 100% unmodified official Google Play Store `com.ankama.dofustouch` APK across native attached Android profiles and/or multiple physical Android devices, governed by Constitution `v2.0.0`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - 100% Official Play Store Multi-Profile Launch (Priority: P1)

As a DOFUS Touch player, I want DTSync to detect and launch only the unmodified official Google Play Store `com.ankama.dofustouch` package across my native attached Android profiles (Main `User 0`, Island / Work Profile, OEM Dual App / App Cloner, Samsung Secure Folder `User 150`) and across multiple Android devices (for 4+ accounts), without modifying APKs or touching User 0 destructively.

**Acceptance Scenarios**:

1. **Given** an Android device with `com.ankama.dofustouch` installed on Main `User 0` and attached profiles (Island / Work Profile, OEM Dual App, or Samsung Secure Folder `User 150`), **When** DTSync detects accounts, **Then** each native profile is listed ready to launch on its own isolated `scrcpy --new-display` window using the exact unmodified `com.ankama.dofustouch` package.
2. **Given** a connected Android device, **When** any UI or IPC action runs, **Then** zero APK extraction, patching, re-signing, cloning, or User 0 package modification/uninstallation is possible.

---

### User Story 2 - Built-In 5-Tab Official Multi-Profile Setup Guide (Priority: P1)

As a player setting up 2 to 8 official accounts, I want a clear, reassuring built-in 5-tab setup guide in DTSync covering Main Profile, Island / Work Profile, OEM Dual App / App Cloner (Xiaomi, OnePlus, OPPO, Honor, Samsung), Samsung Secure Folder (`User 150`, including post-reboot unlock and Knox `FLAG_SECURE` note), and plugging a 2nd Android device for 4+ accounts.

**Acceptance Scenarios**:

1. **Given** the user clicks `Guide` or `Guide comptes`, **When** the modal opens, **Then** it displays the 5-tab official multi-profile setup guide with zero references to `Préparer (1 clic)`, APK cloning, OAuth clone choosers, or `tools/jre/`.

---

### User Story 3 - Clean Portable Packaging & Supply-Chain Safety Audit (Priority: P1)

As a maintainer shipping portable releases, I want `tools/` and `dist/DTSync-Portable-v*.zip` to contain strictly official ADB + `scrcpy` binaries (plus DLLs, `LICENSE.txt`, `README.md`, `manifest.sha256`), with zero JRE, zero JARs, and zero keystore artifacts.

**Acceptance Scenarios**:

1. **Given** a developer runs `package_dtsync.ps1`, **When** syncing `dist\DTSync-Portable\tools` and building the ZIP archive, **Then** any stale `jre/`, `APKEditor.jar`, or `uber-apk-signer.jar` is deleted before `manifest.sha256` generation, and the ZIP audit rejects any `.jar`, `(^|/)jre/`, or `clone_keystore` entry.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Remove all APK cloner code (`src/cloner/`), cloner IPC/UI actions, OAuth clone routing, `tools/jre/`, `tools/APKEditor.jar`, and `tools/uber-apk-signer.jar`.
- **FR-002**: Restrict game execution strictly to unmodified official Google Play Store `com.ankama.dofustouch` across native attached Android profiles (`User 0`, Island / Work Profile, OEM Dual App / Clone, Samsung Secure Folder `User 150`) and multi-device setups (2nd Android device for 4+ accounts), keeping User `0` strictly read-only.
- **FR-003**: Provide a built-in 5-tab setup guide and aligned documentation (`README.md`, `README.en.md`, `docs/GUIDE_COMPLET_A_A_Z.md`, `docs/CGU_ANKAMA_ET_CONFORMITE.md`, `SECURITY.md`, `LICENSE`, `tools/README.md`, `CHANGELOG.md`) with zero em dashes (`U+2014`).
- **FR-004**: Update `package_dtsync.ps1` to require only ADB + `scrcpy` + DLLs + `LICENSE.txt`, purge stale `jre/` and cloner `.jar` files from `$portableTools` before `Write-ToolsManifest`, and fail the ZIP audit if any `.jar`, `jre/`, or `clone_keystore` entry exists.
- **FR-005**: Amend `.specify/memory/constitution.md` to `v2.0.0` codifying the strict no-cloner / official-APK-only mandate.

## Success Criteria *(mandatory)*

- **SC-001**: `tools/` contains zero `jre/` directory and zero `.jar` files; `package_dtsync.ps1` ZIP audit enforces zero `.jar`, `jre/`, `clone_keystore`, and `.apk` entries.
- **SC-002**: `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `npm test`, and `npm run build` pass with zero warnings or failures.
- **SC-003**: Zero em dashes (`U+2014`) exist in any modified or created documentation, packaging, or specification file.
