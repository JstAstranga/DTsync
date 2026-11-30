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

## Key Features (v1.1.0)

* **100% Real Android Hardware (Zero Emulators)**: DOFUS Touch executes natively on your physical Android device. Windows only displays low-latency virtual display streams via **Google ADB** and **scrcpy**.
* **Strictly Fair-Play Compliant (`1 click = 1 action`)**: zero bots, zero macros, zero input broadcasting across accounts. Shortcuts (`F1`-`F8`, `²`, mouse thumb buttons, clickable `?` cheatsheet) only switch Windows foreground focus between open windows.
* **Multi-Device & 1-Click Local Cloning (up to 4 accounts per device)**: without needing third-party tools like Island or Shelter, click **`Préparer (1 clic)`** in DTSync to create up to 3 isolated local slots from the official app already installed on your Android device (local APK packaging/signing with the bundled `tools/jre/` runtime and ADB install). Existing Android Work / Shelter / Island / Dual App profiles are also detected automatically with smart per-account OAuth routing.
* **Guided USB & Wireless Wi-Fi Setup**: live USB Debugging test (`Guide USB`), **Android 11+ QR Code Wi-Fi pairing**, **1-Click USB -> Wi-Fi**, **6-digit wireless pairing code**, **LAN scanner**, live mDNS discovery, and **automatic Wi-Fi port sync** in `saved_devices.json`.
* **Real-Time Quality & Telemetry (Quality Tab)**: **H.264 / H.265 / AV1** up to **120 FPS**, **Auto USB / Wi-Fi codec profile** (H.264 on USB, H.265 + 1s IDR on Wi-Fi), **Wi-Fi Anti-Drop (1s IDR)**, native **Direct3D** rendering, interactive `?` beginner tooltips, and live sensors (`BAT`, `TMP`, `CPU`, `GPU`, `RAM`, live `FPS` via `scrcpy --print-fps`, `NET`, `LAT`).
* **Layout, Mirror Pro & Multi-Monitor Guard (Format Tab)**: **2K / 1080p / 900p / 720p** display modes, **Grid** / **Focus (72% + thumbnails)** tiling, **Auto-Tile on Launch**, multi-monitor placement memory with unplugged-monitor reachability guard, **Windows 11 colored active borders**, 1-click **15-class selector**, and **Mirror Pro** (orientation lock, `W:H:X:Y` crop, **UHID gamepad**).
* **System, Smart Audio, Protection & Capture (System Tab)**: **Smart Audio Focus** (per-window Windows auto-ducking at `12%` or `Mute` + optional `--audio-dup`), **Protect Game on scrcpy Close** (`--no-vd-destroy-content`), **Minimize to System Tray** (`Show` / `Mini-HUD` / `Quit`), **Confort Session** (Screen-Off `Alt+O` + 80% Charge Limit on plugged Samsung devices + Background FPS Eco), **UHID keyboard**, **PNG screenshots**, **Clipboard PNG** (`Ctrl+Shift+S`), corner **PiP** (`Ctrl+Shift+P`), and per-display **`.mkv` recording**.
* **Cockpits & Built-In Companions**: streamlined **Mirror Zen** view, compact **Mini-HUD** switcher, **Almanax** (`Today` + **30-day** forecast with profession/bonus filters, dynamic `Team xN` multiplier, and 1-click team check), **Manual Game Timers** (`00:00 UTC` + custom countdowns), per-Team scratchpad & **Daily Team Tasks**, filterable log drawer, live GitHub release checker, **FR/EN/ES** UI, and **12 themes** (including **Nuit Ambre Doux**).

| Tasks & Activity Journal |
| :---: |
| ![Daily Tasks & Log Drawer](docs/images/08-onglet-taches-et-journal.png) |

---

## Requirements & Installation

### Option 1: Portable Release (Windows 10 / 11 64-bit, Android only)
1. Download the latest `DTSync-Portable-v*.zip` from **Releases** and extract the entire folder (keep `tools/` next to `DTSync.exe`).
2. *(No manual Java install needed)* Portable releases bundle a lightweight `tools/jre/` runtime for 1-click isolated cloning (`APKEditor.jar` / `uber-apk-signer.jar`).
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
