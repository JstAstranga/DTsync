use anyhow::Result;
use std::path::PathBuf;

pub fn discover_adb_path() -> Result<PathBuf> {
    if let Ok(tools_dir) = crate::storage::resolve_exe_tools_dir() {
        for candidate in [
            tools_dir.join("adb.exe"),
            tools_dir.join("platform-tools").join("adb.exe"),
        ] {
            if candidate.is_file() {
                crate::storage::verify_tool_sha256(&tools_dir, &candidate)?;
                let canon = candidate
                    .canonicalize()
                    .map(crate::storage::clean_windows_extended_path)
                    .unwrap_or(candidate);
                return Ok(canon);
            }
        }
    }

    if crate::storage::is_test_binary_process() {
        // Keep test-mode discovery non-panicking even if tools/ is absent in an isolated CI runner,
        // without falling back to ambient PATH or cwd/tools.
        if let Ok(exe_path) = std::env::current_exe()
            && let Some(dir) = exe_path.parent()
        {
            return Ok(dir.join("tools").join("adb.exe"));
        }
        return Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tools")
            .join("adb.exe"));
    }

    anyhow::bail!(
        "Outil adb.exe introuvable ou corrompu dans le dossier tools/ de l'application."
    )
}
