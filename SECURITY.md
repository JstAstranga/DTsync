# Security Policy

## Reporting a Vulnerability

If you discover a security or hardware-safety issue in DTSync (for example: command injection in ADB/process handling, unintended package removal risk, credential exposure in logs, or unsafe file operations), please report it privately before disclosing it publicly:

- Open a private security advisory on GitHub Security (`Security > Advisories > Report a vulnerability`) or contact **jstastranger** on Discord.

Please never include Wi-Fi pairing codes, personal IP addresses, or Ankama account tokens in public issues or logs.

## Security Guarantees by Design
- External URL launching (`open_external_url`) is restricted to a strict compile-time HTTPS allowlist.
- Wireless pairing codes (`******`) are redacted from activity logs.
- Cloning cleanup (`uninstall_package` / `delete_clone`) refuses to strip `--user` from `com.ankama.dofustouch` on User 0 so your primary installation can never be wiped accidentally.
- AXML / `resources.arsc` binary parsing enforces explicit bounds validation against malformed manifests.
