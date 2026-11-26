# Outils Runtime (`tools/`)

Ce dossier contient uniquement la documentation et les licences pour le dépôt source GitHub afin d'éviter de stocker des binaires lourds (`.exe`, `.dll`, `.jar`) dans Git.

Pour exécuter **DTSync** depuis la source en local, placez dans ce dossier les outils officiels suivants :

1. **Google Android SDK Platform-Tools (`adb.exe`, `AdbWinApi.dll`, `AdbWinUsbApi.dll`)**
   * Source officielle Google : https://developer.android.com/tools/releases/platform-tools
2. **scrcpy (`scrcpy.exe`, `scrcpy-server`, DLLs associées)**
   * Source officielle Genymobile : https://github.com/Genymobile/scrcpy/releases
3. **Outils Java optionnels** *(uniquement requis si vous utilisez la création d'emplacements isolés)* :
   * `APKEditor.jar`
   * `uber-apk-signer.jar`

> Si vous utilisez une archive **Portable** publiée dans l'onglet **Releases** de GitHub, tous les binaires requis sont déjà inclus prêts à l'emploi dans `tools/`.
