# Outils Runtime (`tools/`)

Ce dossier contient uniquement la documentation et les licences pour le dépôt source GitHub afin d'éviter de stocker des binaires lourds (`.exe`, `.dll`) dans Git.

Pour exécuter **DTSync** depuis la source en local, placez dans ce dossier les outils officiels suivants :

1. **Google Android SDK Platform-Tools (`adb.exe`, `AdbWinApi.dll`, `AdbWinUsbApi.dll`)**
   * Source officielle Google : https://developer.android.com/tools/releases/platform-tools
2. **scrcpy (`scrcpy.exe`, `scrcpy-server`, DLLs associées : `SDL3.dll`, `avcodec-63.dll`, `avformat-63.dll`, `avutil-61.dll`, `swresample-7.dll`, `libusb-1.0.dll`)**
   * Source officielle Genymobile : https://github.com/Genymobile/scrcpy/releases
   * *(Licences complètes FFmpeg / libusb / SDL3 / Apache-2.0 détaillées dans `LICENSE.txt` et [`../LICENSE`](../LICENSE)).*

> Si vous utilisez une archive **Portable** publiée dans l'onglet **Releases** de GitHub, tous les binaires requis (ADB + scrcpy) sont déjà inclus prêts à l'emploi dans `tools/`. Aucun moteur Java ni outil de modification d'APK n'est requis ou distribué.
