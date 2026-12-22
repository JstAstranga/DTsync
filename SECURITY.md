# Security Policy

## Reporting a Vulnerability

If you discover a security or hardware-safety issue in DTSync (for example: command injection in ADB/process handling, unintended package removal risk, credential exposure in logs, or unsafe file operations), please report it privately before disclosing it publicly:

- Open a private security advisory on GitHub Security (`Security > Advisories > Report a vulnerability`) or contact **jstastranger** on Discord.

Please never include Wi-Fi pairing codes, personal IP addresses, or Ankama account tokens in public issues or logs.

## Security Guarantees by Design
- External URL launching (`open_external_url`) is restricted to a strict compile-time HTTPS allowlist.
- Wireless pairing codes (`******`) are redacted from activity logs.
- DTSync runs strictly the unmodified official Google Play Store `com.ankama.dofustouch` APK across native attached Android profiles (Main User 0, Island / Work Profile, OEM Dual App / Clone, Samsung Secure Folder). Zero APK modification, zero re-signing, and zero bundled JRE or JAR tools exist anywhere in the codebase or release archives.
- User 0 (`com.ankama.dofustouch`) is strictly protected as read-only so your primary Play Store installation can never be modified or wiped by DTSync.
