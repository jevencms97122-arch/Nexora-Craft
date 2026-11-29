//! Exceptions antivirus pour Nexora Shield.
//!
//! Un anti-triche lit la liste des programmes et l'état du système : certains antivirus le bloquent
//! ou le mettent en quarantaine par erreur. Le joueur peut, de lui-même, l'ajouter aux exceptions :
//! - Windows Defender : le launcher le fait après la fenêtre de confirmation administrateur de
//!   Windows (rien n'est changé sans le « Oui » du joueur) ;
//! - Avast : aucun moyen officiel de le faire depuis un autre programme, le launcher donne le
//!   chemin à copier et ouvre Avast.

use std::path::PathBuf;

use crate::error::{AppError, AppResult};

/// Dossier de travail de Nexora Shield (ProgramData).
fn shield_data_dir() -> PathBuf {
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_string());
    PathBuf::from(program_data).join("NexoraShield")
}

/// Emplacements de Nexora Shield à mettre en exception : les copies de NexoraShield.exe livrées
/// avec le launcher et son dossier de travail, s'ils existent.
fn shield_paths(app: &tauri::AppHandle) -> Vec<PathBuf> {
    use tauri::Manager;
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Ok(res) = app.path().resource_dir() {
        paths.push(res.join("shield").join("NexoraShield.exe"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("shield").join("NexoraShield.exe"));
        }
    }
    let data = shield_data_dir();
    paths.push(data.join("NexoraShield.exe"));
    paths.push(data);
    let mut found: Vec<PathBuf> = Vec::new();
    for path in paths {
        let path = dunce_path(path);
        if path.exists() && !found.contains(&path) {
            found.push(path);
        }
    }
    found
}

/// Chemin sans le préfixe « \\?\ » que Windows ajoute parfois (illisible pour Defender et Avast).
fn dunce_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => path,
    }
}

/// Chemin de NexoraShield.exe à donner au joueur (pour Avast) : le premier trouvé.
pub fn shield_exe_path(app: &tauri::AppHandle) -> Option<String> {
    shield_paths(app)
        .into_iter()
        .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
        .map(|p| p.to_string_lossy().to_string())
}

/// Texte PowerShell entre apostrophes (une apostrophe s'écrit en double).
fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// Ajoute Nexora Shield aux exclusions de Windows Defender, après la confirmation administrateur.
#[cfg(windows)]
pub async fn add_defender_exclusion(app: &tauri::AppHandle) -> AppResult<()> {
    use base64::Engine;

    let paths = shield_paths(app);
    if paths.is_empty() {
        return Err(AppError::Other("Nexora Shield est introuvable : réinstalle le launcher.".into()));
    }
    let list = paths.iter().map(|p| ps_quote(&p.to_string_lossy())).collect::<Vec<_>>().join(",");
    let exes = paths
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
        .map(|p| ps_quote(&p.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(",");
    // Commande lancée en administrateur : 0 si tout est ajouté, 2 si Defender refuse (désactivé
    // parce qu'un autre antivirus comme Avast le remplace, ou géré par une organisation).
    let mut inner = format!("try {{ Add-MpPreference -ExclusionPath {list} -ErrorAction Stop");
    if !exes.is_empty() {
        inner.push_str(&format!("; Add-MpPreference -ExclusionProcess {exes} -ErrorAction Stop"));
    }
    inner.push_str("; exit 0 } catch { exit 2 }");
    let encoded = base64::engine::general_purpose::STANDARD
        .encode(inner.encode_utf16().flat_map(|u| u.to_le_bytes()).collect::<Vec<u8>>());
    // Start-Process -Verb RunAs affiche la fenêtre de confirmation de Windows ; un refus lève une
    // erreur, rapportée par le code 1223 (« opération annulée par l'utilisateur »).
    let outer = format!(
        "try {{ $p = Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru \
         -ArgumentList '-NoProfile','-NonInteractive','-EncodedCommand','{encoded}'; exit $p.ExitCode }} \
         catch {{ exit 1223 }}"
    );
    let status = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &outer])
        .creation_flags(0x0800_0000) // pas de fenêtre console
        .status()
        .await
        .map_err(|_| AppError::Other("Impossible d'ouvrir PowerShell pour configurer Windows Defender.".into()))?;
    match status.code() {
        Some(0) => Ok(()),
        Some(1223) => Err(AppError::Other(
            "Ajout annulé : clique sur « Oui » dans la fenêtre de Windows pour autoriser l'exception.".into(),
        )),
        Some(2) => Err(AppError::Other(
            "Windows Defender a refusé l'exception. S'il est remplacé par un autre antivirus (Avast...), \
             ajoute Nexora Shield dans celui-ci avec les étapes ci-dessous."
                .into(),
        )),
        _ => Err(AppError::Other("Windows Defender n'a pas pu être configuré. Réessaie.".into())),
    }
}

#[cfg(not(windows))]
pub async fn add_defender_exclusion(_app: &tauri::AppHandle) -> AppResult<()> {
    Err(AppError::Other("Windows Defender n'existe que sous Windows.".into()))
}

/// Ouvre l'interface d'Avast, si elle est installée.
pub fn open_avast() -> AppResult<()> {
    let roots = ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|var| std::env::var(var).ok())
        .collect::<Vec<_>>();
    for root in roots {
        for exe in ["Avast Software\\Avast\\AvastUI.exe", "AVAST Software\\Avast\\AvastUI.exe"] {
            let path = PathBuf::from(&root).join(exe);
            if path.exists() {
                std::process::Command::new(path)
                    .spawn()
                    .map_err(|_| AppError::Other("Avast n'a pas pu être ouvert.".into()))?;
                return Ok(());
            }
        }
    }
    Err(AppError::Other("Avast n'est pas installé sur ce PC.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_powershell_strings() {
        assert_eq!(ps_quote(r"C:\Program Files\Nexora"), r"'C:\Program Files\Nexora'");
        assert_eq!(ps_quote("C:\\l'ami"), "'C:\\l''ami'");
    }

    #[test]
    fn strips_verbatim_prefix() {
        assert_eq!(dunce_path(PathBuf::from(r"\\?\C:\x\NexoraShield.exe")), PathBuf::from(r"C:\x\NexoraShield.exe"));
    }
}
