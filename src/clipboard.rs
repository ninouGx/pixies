use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::{Context, Result};

/// Reads the Wayland primary selection (the text currently highlighted),
/// returning `None` when nothing is selected.
pub fn read_primary_selection() -> Option<String> {
    let output = Command::new("wl-paste")
        .args(["--primary", "--no-newline"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Copies text to the regular clipboard. `wl-copy` forks a child that keeps
/// serving the clipboard after pixies exits, so the text stays pasteable.
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut child = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .spawn()
        .context("impossible de lancer wl-copy")?;
    child
        .stdin
        .take()
        .context("stdin de wl-copy indisponible")?
        .write_all(text.as_bytes())
        .context("écriture vers wl-copy échouée")?;
    child.wait().context("wl-copy a échoué")?;
    Ok(())
}
