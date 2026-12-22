# DTSync : Multi-Comptes DOFUS Touch sur PC depuis Android Réel (USB & Wi-Fi)

**Français** | [English](README.en.md)

[![CI](https://github.com/JstAstranga/DTsync/actions/workflows/ci.yml/badge.svg)](https://github.com/JstAstranga/DTsync/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6.svg)](#prérequis--installation)
[![Android](https://img.shields.io/badge/Android-Uniquement_%7C_iOS_non_support%C3%A9-3DDC84.svg)](#prérequis--installation)
[![License: MIT](https://img.shields.io/badge/License-MIT-10B981.svg)](LICENSE)
[![Fair-Play](https://img.shields.io/badge/Ankama%20CGU-Matériel%20Réel%20%7C%201%20Clic%20%3D%201%20Action-00B894.svg)](docs/CGU_ANKAMA_ET_CONFORMITE.md)

**DTSync** est une application Windows native et open source écrite en **Rust** + **React / WebView2** permettant de jouer en multi-comptes à **DOFUS Touch** sur écran PC **directement depuis vos vrais téléphones et tablettes Android**, en **USB** ou en **Wi-Fi sans fil**.

**Zéro émulateur. Zéro bot. Zéro macro. 1 clic = 1 action sur 1 compte.**

> [!IMPORTANT]
> ### Compatibilité : Android & Windows uniquement (iOS non supporté)
> DTSync fonctionne **exclusivement sur PC Windows 10 / 11 (64-bit) avec un smartphone ou une tablette Android** (via Google ADB et `scrcpy`).
> **Les appareils Apple iOS (iPhone / iPad) et macOS / Linux ne sont pas compatibles.**

> [!NOTE]
> **Transparence :** DTSync est un outil communautaire indépendant. Il n'est ni affilié à, ni sponsorisé par, ni officiellement approuvé par Ankama Games. Voir [docs/CGU_ANKAMA_ET_CONFORMITE.md](docs/CGU_ANKAMA_ET_CONFORMITE.md).

![Dashboard Principal DTSync](docs/images/01-dashboard-principal.png)

---

## Documentation complète & Ressources

* **[Guide Complet A à Z : chaque fonction et option expliquée en détail](docs/GUIDE_COMPLET_A_A_Z.md)**
* **[Charte Fair-Play & Conformité Technique aux CGU d'Ankama](docs/CGU_ANKAMA_ET_CONFORMITE.md)**
* **[Prérequis outils runtime (`tools/`)](tools/README.md)**
* **[Licence MIT & Notices Tiers / Propriété Intellectuelle](LICENSE)**

---

## Fonctionnalités principales (v1.5.0)

* **100 % matériel Android réel (Zéro Émulateur)** : DOFUS Touch tourne nativement sur le processeur de votre appareil Android. Votre PC affiche simplement des fenêtres à faible latence via **Google ADB** et **scrcpy**.
* **Strictement conforme au Fair-Play (`1 clic = 1 action`)** : aucun bot, aucune macro, ni contrôle simultané de plusieurs comptes. Les raccourcis (`F1`-`F8`, `²`, boutons latéraux souris, fiche `?` cliquable) changent uniquement la fenêtre active au premier plan.
* **Multi-Appareils & Profils Natifs Android 100 % Officiels** : DTSync exécute **exclusivement l'application officielle Google Play Store (`com.ankama.dofustouch`) sans aucune modification d'APK ni re-signature**. Cumulez plusieurs comptes sur un même appareil grâce aux profils rattachés natifs d'Android (**Profil Principal `User 0`**, **Island / Profil Pro**, **Clone intégré / Dual App** constructeur, **Dossier Sécurisé Samsung `User 150`**), ou branchez un **2e appareil Android** (USB ou Wi-Fi) pour jouer à 4 comptes et plus en toute fluidité. Un **guide interactif en 5 onglets** est intégré directement dans l'application (`Guide comptes`).
* **Assistant USB & Wi-Fi complet avec reconnexion intelligente** : test live du débogage USB (`Guide USB`, pilote Windows natif `ADB_LIBUSB=0`), connexion Wi-Fi par **QR Code (Android 11+ avec découverte mDNS native Rust)**, **Câble USB en 1 clic**, **Code à 6 chiffres** ou **Scanner réseau LAN**, et **mise à jour automatique du port Wi-Fi mémorisé** dans `saved_devices.json`.
* **Qualité Vidéo & Réseau (Onglet Qualité)** : encodage **H.264 / H.265 / AV1** jusqu'à **120 FPS**, **Profil auto USB / Wi-Fi** (H.264 sur USB, H.265 + IDR 1s en Wi-Fi), **Anti-coupure Wi-Fi (IDR 1s)**, rendu matériel **Direct3D** sous Windows, infobulles débutant `?` intégrées et compteurs live (`BAT`, `TMP`, `CPU`, `GPU`, `RAM`, `FPS` via `scrcpy --print-fps`, `NET`, `LAT`).
* **Disposition, Miroir Pro & Protection Multi-Écrans (Onglet Format)** : formats **2K / 1080p / 900p / 720p**, zoom/champ de vision adapté, agencement **Grille** (manuel ou **Grille auto au lancement**) ou **Focus (72 % + vignettes)**, mémorisation multi-écrans avec garde anti-écran débranché, **Bordures actives Windows 11** colorées selon la classe, sélecteur rapide **15 classes** et **Miroir Pro** (verrouillage orientation `@90°..270°`, recadrage `W:H:X:Y`, manette **UHID**).
* **Système, Audio, Protection & Captures (Onglet Système)** : **Focus Audio Intelligent** (auto-ducking Windows par fenêtre active + option `--audio-dup` tablette/PC), **Audio-Ping** passif + **Dock d'aperçu GPU 0 % CPU (DWM)**, **Bypass Charging** (badge live 0 mA), **Whitelist Doze par profil**, **Purge RAM 1-clic**, **Confidentialité Streamer**, **Protéger le jeu si scrcpy ferme** (`--no-vd-destroy-content`), **Réduire dans le Systray**, protection de dalle (`Alt+O`), **Confort Session** en 1 clic, **Limite Charge 80 %** (Samsung), clavier physique **UHID**, **Capture PNG** (`Ctrl+Shift+S`), **PiP** (`Ctrl+Shift+P`), **Capture PC 60 FPS MP4 + Audio WASAPI AAC**, et **Instant Replay 30 s** (`Ctrl+Shift+R`).
* **Cockpits & Outils compagnons intégrés** : **Mode Miroir Zen** épuré, **Mini-Barre HUD** compacte (`Ctrl+Shift+H`), calendrier **Almanax** (`Jour J` + **30 jours** d'avance avec recherche, filtres métiers/bonus `XP+` / `Craft+` / `Drop+` / `Éco+`, bascule `1 Perso` / `Team xN` et coche équipe), **Minuteurs Jeu manuels** (`00:00 UTC` + chronos libres), **Mémo par Équipe**, **Tâches quotidiennes d'équipe**, journal filtrable, mises à jour intégrées GitHub Releases avec empreintes SHA-256 gravées dans le binaire, interface **FR / EN / ES** et **13 thèmes** visuels (dont **Ivoire Jour** clair WCAG AA et **Nuit Ambre Doux**).

---

## Galerie des fonctionnalités

| Assistant Débogage USB (Test Live) | Connexion Wi-Fi (QR Code / USB / 6 chiffres) |
| :---: | :---: |
| ![Guide USB Test Live](docs/images/02-guide-usb-test.png) | ![Connexion Wi-Fi QR Code](docs/images/03-wifi-qr-et-usb.png) |

| Guide Multi-Comptes 100 % Officiel | Onglet Format, Angle & Disposition |
| :---: | :---: |
| ![Guide Multi-Comptes Officiel](docs/images/04-multi-comptes-oauth.png) | ![Format et Disposition](docs/images/05-onglet-format-raccourcis.png) |

| Onglet Système, Capture & Raccourcis | Almanax (Jour J + 7 Jours Team xN) |
| :---: | :---: |
| ![Système et Capture](docs/images/06-onglet-systeme-capture.png) | ![Almanax Team xN](docs/images/07-onglet-almanax.png) |

| Tâches Quotidiennes d'Équipe & Journal d'Activité |
| :---: |
| ![Tâches et Journal](docs/images/08-onglet-taches-et-journal.png) |

---

## Prérequis & Installation

### Option 1 : Version portable (Windows 10 / 11 64-bit, Android uniquement)
1. Téléchargez la dernière archive portable depuis l'onglet **Releases** et extrayez-la intégralement (gardez `tools/` à côté de `DTSync.exe`).
2. *(Aucun moteur Java ni modification d'APK)* Installez l'application officielle **DOFUS Touch** depuis le Google Play Store sur votre profil principal et vos profils rattachés Android natifs (Profil Pro / Island, Dual App / Clone constructeur, Dossier Sécurisé Samsung, ou 2e appareil Android).
3. Activez le **Débogage USB** sur votre smartphone ou tablette Android *(Android 10+ recommandé ; iPhone / iPad sous iOS non supportés)*.
4. Lancez `DTSync.exe`, connectez votre appareil en USB ou en Wi-Fi, puis suivez le **[Guide Complet A à Z](docs/GUIDE_COMPLET_A_A_Z.md)**.
   > **Note Windows SmartScreen :** DTSync n'étant pas signé numériquement par un certificat payant, Windows Defender peut afficher *"Windows a protégé votre ordinateur"* au premier lancement. Cliquez sur **Informations complémentaires > Exécuter quand même**.

### Option 2 : Compiler depuis les sources (Développeurs)

Prérequis : **Rust (édition 2024)**, **Node.js 20+ / npm**, **WebView2 Runtime** (inclus dans Windows 10/11), et les binaires officiels dans `tools/` (voir [tools/README.md](tools/README.md)).

```powershell
# 1. Tester et construire le frontend React + Tailwind v4 (génère src/ui/index.html)
cd frontend
npm install
npm test
npm run build

# 2. Vérifier Clippy et exécuter tous les tests unitaires
cd ..
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

# 3. Compiler l'exécutable optimisé en Release (target/release/dtsync.exe ou DTSync.exe via package_dtsync.ps1)
cargo build --locked --release
```

---

## Architecture du code source

```text
dtsync/
├── src/
│   ├── main.rs            # Boucle Win32/Tao, WebView2, télémétrie & polling ADB async
│   ├── lib.rs             # Modules principaux exportés
│   ├── adb/               # Client ADB, détection des profils natifs, vitals, Wi-Fi/QR/mDNS
│   ├── scrcpy/            # Arguments scrcpy, miroir, affichage virtuel, écran éteint
│   ├── capture/           # Captures PNG et enregistrement vidéo .mkv
│   ├── almanax/           # Récupération et cache local des offrandes Almanax (J à J+30)
│   ├── window/            # Agencement Grille/Focus, Focus Audio, PiP, Systray, raccourcis Win32, Teams
│   ├── ipc/               # Pont JSON <-> WebView2 (devices, accounts, workspace)
│   └── ui/                # Bundle HTML autonome compilé depuis frontend/
├── frontend/              # Interface React 19 + TypeScript + Tailwind v4 (Vite Singlefile)
├── tests/                 # Suite de tests Rust (unitaires, contrats UI, garde anti-fuite)
├── tools/                 # Documentation & licences des binaires ADB / scrcpy (non versionnés)
└── docs/                  # Guide Complet A à Z, Charte CGU Ankama et captures vérifiées
```

---

## Contribuer & Sécurité

Les contributions améliorant la prise en charge des constructeurs Android, la stabilité Wi-Fi/mDNS ou l'ergonomie sont les bienvenues.

Toute Pull Request introduisant une automatisation de jeu, une macro, une duplication d'entrées multi-comptes ou un fichier protégé appartenant à Ankama Games sera refusée.
