# DTSync - Multi-Account DOFUS Touch on PC from Real Android Hardware (USB & Wi-Fi)

[Français](README.md) | **English**

[![CI](https://github.com/JstAstranga/DTsync/actions/workflows/ci.yml/badge.svg)](https://github.com/JstAstranga/DTsync/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6.svg)](#requirements--installation)
[![Android](https://img.shields.io/badge/Android-Only_%7C_iOS_not_supported-3DDC84.svg)](#requirements--installation)
[![License: MIT](https://img.shields.io/badge/License-MIT-10B981.svg)](LICENSE)
[![Fair-Play](https://img.shields.io/badge/Ankama%20ToS-Real%20Hardware%20%7C%201%20Click%20%3D%201%20Action-00B894.svg)](docs/CGU_ANKAMA_ET_CONFORMITE.md)

**DTSync** is a native open-source Windows application written in **Rust** + **React / WebView2** that lets you play **DOFUS Touch** multi-account on your PC monitor **directly from your real Android phones and tablets**, over **USB** or **wireless Wi-Fi**.

**Zero emulators. Zero bots. Zero macros. Strictly 1 click = 1 action on 1 account.**

> [!IMPORTANT]
> ### Compatibility: Android & Windows Only (iOS not supported)
> DTSync runs **exclusively on Windows 10 / 11 (64-bit) PCs paired with an Android phone or tablet** (via Google ADB and `scrcpy`).
> **Apple iOS devices (iPhone / iPad) and macOS / Linux hosts are not supported.**

> [!NOTE]
> **Transparency:** DTSync is an independent community open-source tool. It is neither affiliated with, sponsored by, nor officially endorsed by Ankama Games. See [docs/CGU_ANKAMA_ET_CONFORMITE.md](docs/CGU_ANKAMA_ET_CONFORMITE.md).

![DTSync Main Dashboard](docs/images/01-dashboard-principal.png)

---

## Documentation & Resources

* **[Complete A-to-Z Guide (FR)](docs/GUIDE_COMPLET_A_A_Z.md)**
* **[Fair-Play Charter & Ankama ToS Compliance (FR)](docs/CGU_ANKAMA_ET_CONFORMITE.md)**
* **[Changelog](CHANGELOG.md)** | **[Contributing](CONTRIBUTING.md)** | **[Security Policy](SECURITY.md)**
* **[Runtime Tools Requirements (`tools/`)](tools/README.md)**
* **[MIT License & Third-Party Notices](LICENSE)**

---

## Key Features (v1.5.0)

* **100% Real Android Hardware (Zero Emulators)**: DOFUS Touch executes natively on your physical Android device. Windows only displays low-latency virtual display streams via **Google ADB** and **scrcpy**.
* **Strictly Fair-Play Compliant (`1 click = 1 action`)**: zero bots, zero macros, zero input broadcasting across accounts. Shortcuts (`F1`-`F8`, `²`, mouse thumb buttons, clickable `?` cheatsheet) only switch Windows foreground focus between open windows.
* **Multi-Device & 100% Official Native Android Profiles**: DTSync runs **strictly the unmodified official Google Play Store `com.ankama.dofustouch` APK** with zero APK modification, zero re-signing, and zero bundled Java runtime. Combine multiple official accounts per device using native attached Android profiles (**Main `User 0`**, **Island / Work Profile**, **OEM Dual App / App Cloner**, **Samsung Secure Folder `User 150`**), or connect a **2nd Android device** (USB or Wi-Fi) for 4+ smooth official accounts, guided by the built-in **5-tab Multi-Account Guide**.
* **Guided USB & Wireless Wi-Fi Setup**: live USB Debugging test (`Guide USB`, native Windows `ADB_LIBUSB=0` driver path), **Android 11+ QR Code Wi-Fi pairing (native Rust mDNS discovery)**, **1-Click USB -> Wi-Fi**, **6-digit wireless pairing code**, **LAN scanner**, and **automatic Wi-Fi port sync** in `saved_devices.json`.
* **Real-Time Quality & Telemetry (Quality Tab)**: **H.264 / H.265 / AV1** up to **120 FPS**, **Auto USB / Wi-Fi codec profile** (H.264 on USB, H.265 + 1s IDR on Wi-Fi), **Wi-Fi Anti-Drop (1s IDR)**, native **Direct3D** rendering, interactive `?` beginner tooltips, and live sensors (`BAT`, `TMP`, `CPU`, `GPU`, `RAM`, live `FPS` via `scrcpy --print-fps`, `NET`, `LAT`).
* **Layout, Mirror Pro & Multi-Monitor Guard (Format Tab)**: **2K / 1080p / 900p / 720p** display modes, **Grid** / **Focus (72% + thumbnails)** tiling, **Auto-Tile on Launch**, multi-monitor placement memory with unplugged-monitor reachability guard, **Windows 11 colored active borders**, 1-click **15-class selector**, and **Mirror Pro** (orientation lock, `W:H:X:Y` crop, **UHID gamepad**).
* **System, Smart Audio, Protection & Capture (System Tab)**: **Smart Audio Focus** (per-window Windows auto-ducking + optional `--audio-dup`), passive **Audio-Ping** glow + **0% CPU DWM Live Preview Dock**, **Bypass Charging** (live 0 mA badge), per-profile **Doze Whitelist**, **1-Click RAM Flush**, **Streamer Privacy**, **Protect Game on scrcpy Close** (`--no-vd-destroy-content`), **Minimize to System Tray**, **Confort Session**, **UHID keyboard**, **Clipboard PNG** (`Ctrl+Shift+S`), corner **PiP** (`Ctrl+Shift+P`), **60 FPS PC MP4 + WASAPI AAC audio capture**, and **30s Instant Replay** (`Ctrl+Shift+R`).
* **Cockpits & Built-In Companions**: streamlined **Mirror Zen** view, compact **Mini-HUD** switcher (`Ctrl+Shift+H`), **Almanax** (`Today` + **30-day** forecast with profession/bonus filters, dynamic `Team xN` multiplier, and 1-click team check), **Manual Game Timers** (`00:00 UTC` + custom countdowns), per-Team scratchpad & **Daily Team Tasks**, filterable log drawer, in-app GitHub Releases updater with compile-time pinned tool SHA-256 hashes, **FR/EN/ES** UI, and **13 themes** (including light WCAG AA **Ivoire Jour** and **Nuit Ambre Doux**).

| Tasks & Activity Journal |
| :---: |
| ![Daily Tasks & Log Drawer](docs/images/08-onglet-taches-et-journal.png) |

---

## Requirements & Installation

### Option 1: Portable Release (Windows 10 / 11 64-bit, Android only)
1. Download the latest `DTSync-Portable-v*.zip` from **Releases** and extract the entire folder (keep `tools/` next to `DTSync.exe`).
2. *(Zero Java runtime, zero APK modification)* Install the official **DOFUS Touch** app from the Google Play Store on your main profile and any native attached Android profiles (Island / Work Profile, OEM Dual App / Clone, Samsung Secure Folder, or a 2nd Android device).
3. Enable **USB Debugging** on your Android tablet/phone *(Android 10+ recommended; iOS is unsupported)*.
4. Launch `DTSync.exe`.
   > **Windows SmartScreen note:** Because portable community releases are not EV-code-signed, Windows Defender SmartScreen may show *"Windows protected your PC"* on first run. Click **More info > Run anyway** (source code and CI builds are open for inspection).

### Option 2: Build from Source (Developers)

Requirements: **Rust (2024 edition)**, **Node.js 20+ / npm**, **WebView2 Runtime** (included on Windows 10/11), and official tools binaries in `tools/` (see [tools/README.md](tools/README.md)).

```powershell
# 1. Run frontend tests & build bundled UI (outputs src/ui/index.html)
cd frontend
npm ci
npm test
npm run build

# 2. Run Clippy & Rust unit tests
cd ..
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

# 3. Build optimized Release executable
cargo build --locked --release
```

---

## Contributing & Safety Rules

Contributions improving Android OEM compatibility, Wi-Fi/mDNS stability, UI accessibility, or tests are welcome (see [CONTRIBUTING.md](CONTRIBUTING.md)).

Any Pull Request introducing game automation, macros, multi-account input broadcasting, or proprietary Ankama binaries/assets will be rejected immediately.
