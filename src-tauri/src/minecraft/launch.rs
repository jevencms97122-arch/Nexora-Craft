use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::accounts::Account;
use crate::error::{AppError, AppResult};
use crate::instances::Instance;
use crate::paths;

use super::install::ResolvedLibraries;
use super::manifest::{ArgValue, ArgumentEntry, VersionDetail};
use super::rules::rules_allow;

#[derive(Debug, Clone, serde::Serialize)]
pub struct GameLogLine {
    pub instance_id: String,
    pub line: String,
    pub stream: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct GameExited {
    pub instance_id: String,
    pub code: Option<i32>,
}

pub(crate) fn extract_natives(natives_jars: &[PathBuf], target_dir: &Path) -> AppResult<()> {
    std::fs::create_dir_all(target_dir)?;
    for jar in natives_jars {
        let file = std::fs::File::open(jar)?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| AppError::Zip(e.to_string()))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| AppError::Zip(e.to_string()))?;
            let name = entry.name().to_string();
            if name.starts_with("META-INF/") || name.ends_with('/') {
                continue;
            }
            if !(name.ends_with(".dll") || name.ends_with(".so") || name.ends_with(".dylib")) {
                continue;
            }
            let out_path = target_dir.join(Path::new(&name).file_name().unwrap());
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            std::fs::write(out_path, buf)?;
        }
    }
    Ok(())
}

fn resolve_arg_values(entries: &[ArgumentEntry], placeholders: &HashMap<&str, String>) -> Vec<String> {
    let mut out = Vec::new();
    for entry in entries {
        match entry {
            ArgumentEntry::Plain(s) => out.push(substitute(s, placeholders)),
            ArgumentEntry::Conditional { rules, value } => {
                if !rules_allow(&Some(rules.clone())) {
                    continue;
                }
                match value {
                    ArgValue::Single(s) => out.push(substitute(s, placeholders)),
                    ArgValue::Many(list) => out.extend(list.iter().map(|s| substitute(s, placeholders))),
                }
            }
        }
    }
    out
}

fn substitute(input: &str, placeholders: &HashMap<&str, String>) -> String {
    let mut result = input.to_string();
    for (key, value) in placeholders {
        result = result.replace(&format!("${{{key}}}"), value);
    }
    result
}

/// `--quickPlayMultiplayer` existe depuis Minecraft 1.20 ; avant, c'était `--server`/`--port`.
fn supports_quick_play(mc_version: &str) -> bool {
    let mut parts = mc_version.split('.');
    let major = parts.next().and_then(|p| p.parse::<u32>().ok());
    let minor = parts.next().and_then(|p| p.split('-').next()).and_then(|p| p.parse::<u32>().ok());
    match (major, minor) {
        (Some(1), Some(minor)) => minor >= 20,
        // Nouveau format de version (ex. « 26.2 »).
        (Some(major), _) => major > 1,
        // Snapshots « 23w14a » : l'année suffit.
        _ => mc_version.get(..2).and_then(|y| y.parse::<u32>().ok()).is_none_or(|year| year >= 23),
    }
}

/// Construit tous les arguments passés à Java : options de la JVM, classe principale, puis
/// arguments du jeu.
pub fn build_args(
    instance: &Instance,
    detail: &VersionDetail,
    client_jar: &Path,
    libs: &ResolvedLibraries,
    account: &Account,
    server: Option<&str>,
    instance_dir: &Path,
    natives_dir: &Path,
) -> Vec<String> {
    let mut classpath: Vec<String> = libs
        .classpath
        .iter()
        .map(|p| p.display().to_string())
        .collect();
    classpath.push(client_jar.display().to_string());
    let classpath_str = classpath.join(";");

    let assets_dir = paths::assets_dir();

    let mut placeholders: HashMap<&str, String> = HashMap::new();
    placeholders.insert("auth_player_name", account.username.clone());
    placeholders.insert("version_name", detail.id.clone());
    placeholders.insert("game_directory", instance_dir.display().to_string());
    placeholders.insert("assets_root", assets_dir.display().to_string());
    placeholders.insert("assets_index_name", detail.assets.clone());
    placeholders.insert("auth_uuid", account.uuid.clone());
    placeholders.insert("auth_access_token", account.minecraft_access_token.clone());
    placeholders.insert("auth_xuid", account.uuid.clone());
    placeholders.insert("clientid", "NexoraCraft".to_string());
    placeholders.insert(
        "user_type",
        (if account.is_offline { "legacy" } else { "msa" }).to_string(),
    );
    placeholders.insert("version_type", "release".to_string());
    placeholders.insert("resolution_width", instance.width.to_string());
    placeholders.insert("resolution_height", instance.height.to_string());
    placeholders.insert("natives_directory", natives_dir.display().to_string());
    placeholders.insert("launcher_name", "NexoraCraft".to_string());
    placeholders.insert("launcher_version", "0.1.0".to_string());
    placeholders.insert("classpath", classpath_str.clone());
    // Utilisés par Forge et NeoForge pour désigner leurs modules.
    placeholders.insert("library_directory", paths::libraries_cache_dir().display().to_string());
    placeholders.insert("classpath_separator", ";".to_string());

    let mut jvm_args = vec![
        format!("-Xms{}M", instance.min_ram_mb),
        format!("-Xmx{}M", instance.max_ram_mb),
        format!("-Djava.library.path={}", natives_dir.display()),
        // Évite les échecs de connexion ("Connection reset") sur les serveurs/tunnels dont la
        // résolution IPv6 est cassée ou non routée : force Java à utiliser IPv4 exclusivement.
        "-Djava.net.preferIPv4Stack=true".to_string(),
    ];
    if !instance.jvm_args.trim().is_empty() {
        jvm_args.extend(instance.jvm_args.split_whitespace().map(|s| s.to_string()));
    }

    let mut game_args: Vec<String> = Vec::new();

    if let Some(arguments) = &detail.arguments {
        jvm_args.extend(resolve_arg_values(&arguments.jvm, &placeholders));
        game_args.extend(resolve_arg_values(&arguments.game, &placeholders));
    } else if let Some(legacy) = &detail.minecraft_arguments {
        game_args.extend(
            legacy
                .split_whitespace()
                .map(|s| substitute(s, &placeholders)),
        );
    }

    // Connexion directe à un serveur au démarrage.
    if let Some(address) = server {
        let (host, port) = crate::servers::split_address(address);
        if supports_quick_play(&instance.mc_version) {
            game_args.push("--quickPlayMultiplayer".to_string());
            game_args.push(format!("{host}:{port}"));
        } else {
            game_args.extend(["--server".to_string(), host, "--port".to_string(), port.to_string()]);
        }
    }

    jvm_args.push("-cp".to_string());
    jvm_args.push(classpath_str);

    let mut full_args = jvm_args;
    full_args.push(detail.main_class.clone());
    full_args.extend(game_args);
    full_args
}


/// Titre de la fenêtre de jeu d'un processus (Windows). Le titre de Minecraft vaut « Minecraft 1.21.11 »
/// au menu, et « Minecraft 1.21.11 - Multijoueur (...) » dès qu'on est dans un monde : le « - » ne
/// dépend donc pas de la langue.
#[cfg(windows)]
fn game_window(pid: u32) -> Option<(isize, String)> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};

    struct Ctx {
        pid: u32,
        found: Option<(isize, String)>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        let mut owner = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut owner));
        if owner == ctx.pid && IsWindowVisible(hwnd).as_bool() {
            let mut buf = [0u16; 256];
            let n = GetWindowTextW(hwnd, &mut buf);
            if n > 0 {
                let title = String::from_utf16_lossy(&buf[..n as usize]);
                if title.starts_with("Minecraft") {
                    ctx.found = Some((hwnd.0 as isize, title));
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }
    let mut ctx = Ctx { pid, found: None };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.found
}

/// Demande la fermeture normale de la fenêtre du jeu.
#[cfg(windows)]
fn close_window(hwnd: isize) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}


/// Nexora Shield : analyse le PC avant de lancer l'instance du serveur officiel. Le jeu ne démarre
/// pas si Shield n'est pas content (triche détectée, Shield absent ou refusé).
#[cfg(windows)]
async fn run_shield(app: &AppHandle, instance_dir: &Path) -> AppResult<()> {
    use tauri::Manager;
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_string());
    let shield_dir = PathBuf::from(&program_data).join("NexoraShield");
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(res) = app.path().resource_dir() {
        candidates.push(res.join("shield").join("NexoraShield.exe"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("shield").join("NexoraShield.exe"));
        }
    }
    candidates.push(shield_dir.join("NexoraShield.exe"));
    let Some(shield) = candidates.into_iter().find(|p| p.exists()) else {
        return Err(AppError::Other("Nexora Shield est introuvable : réinstalle le launcher.".into()));
    };

    let status = Command::new(&shield)
        .arg("--launcher")
        .arg("--dir")
        .arg(instance_dir)
        .creation_flags(0x0800_0000) // pas de fenêtre console
        .status()
        .await
        .map_err(|_| AppError::Other("Nexora Shield n'a pas pu démarrer.".into()))?;
    let code = status.code().unwrap_or(1);
    if code == 0 {
        return Ok(());
    }
    let detail = std::fs::read_to_string(shield_dir.join("status.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(|m| m.to_string()))
        .unwrap_or_default();
    Err(AppError::Other(match code {
        2 => format!("Triche détectée par Nexora Shield :\n{detail}\n\nFerme ou supprime-la pour pouvoir jouer."),
        3 if !detail.is_empty() => detail,
        3 => "Nexora Shield doit être autorisé : relance et clique sur « Oui » dans la fenêtre de Windows.".to_string(),
        _ => "Nexora Shield ne répond pas. Redémarre ton PC puis réessaie.".to_string(),
    }))
}

pub async fn launch(
    app: &AppHandle,
    java_path: &Path,
    instance: &Instance,
    detail: &VersionDetail,
    client_jar: &Path,
    libs: &ResolvedLibraries,
    account: &Account,
    server: Option<&str>,
) -> AppResult<()> {
    let instance_dir = paths::instance_dir(&instance.id);
    let natives_dir = paths::app_data_dir()
        .join("natives")
        .join(&instance.id);
    extract_natives(&libs.natives_jars, &natives_dir)?;

    // Adresse réellement jointe : la redirection DNS (SRV) d'un nom comme « nexora-smp.fr » est
    // résolue ici, par le launcher. Sinon le jeu tente le port 25565 par défaut si sa propre
    // résolution échoue sur le PC du joueur, et affiche « Connexion refusée : getsockopt ».
    let resolved_server = match server {
        Some(address) => {
            let (host, port) = crate::servers::resolve_address(address).await;
            Some(format!("{host}:{port}"))
        }
        None => None,
    };
    let full_args = build_args(instance, detail, client_jar, libs, account, resolved_server.as_deref(), &instance_dir, &natives_dir);

    std::fs::create_dir_all(&instance_dir)?;
    // Nexora Shield protège uniquement l'instance du serveur officiel.
    #[cfg(windows)]
    if crate::servers::is_official_instance_name(&instance.name) {
        run_shield(app, &instance_dir).await?;
    }
    crate::skins::sync_offline_pack(&instance_dir, account)?;

    let mut command = Command::new(java_path);
    command
        .args(&full_args)
        .current_dir(&instance_dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    // Pas de fenêtre console (CREATE_NO_WINDOW) : sinon Windows lance un hôte de console
    // (OpenConsole.exe avec Windows Terminal, conhost.exe sinon) qui garde un accès au processus du
    // jeu, et Nexora Shield le prend pour un programme de triche. Les journaux restent lus par les
    // tubes stdout/stderr ci-dessus.
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command.spawn()?;

    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");

    let app_stdout = app.clone();
    let instance_id_stdout = instance.id.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let _ = app_stdout.emit(
                "game-log",
                GameLogLine {
                    instance_id: instance_id_stdout.clone(),
                    line,
                    stream: "stdout".to_string(),
                },
            );
        }
    });

    let app_stderr = app.clone();
    let instance_id_stderr = instance.id.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let _ = app_stderr.emit(
                "game-log",
                GameLogLine {
                    instance_id: instance_id_stderr.clone(),
                    line,
                    stream: "stderr".to_string(),
                },
            );
        }
    });

    // Instance du serveur officiel : quand le joueur quitte le serveur (retour au menu), le jeu se ferme.
    let (kill_tx, mut kill_rx) = tokio::sync::oneshot::channel::<()>();
    #[cfg(windows)]
    if server.is_some() && crate::servers::is_official_instance_name(&instance.name) {
        if let Some(pid) = child.id() {
            tokio::spawn(async move {
                let mut was_in_world = false;
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                    let found = tokio::task::spawn_blocking(move || game_window(pid)).await.ok().flatten();
                    let Some((hwnd, title)) = found else { continue };
                    if title.contains(" - ") {
                        was_in_world = true;
                    } else if was_in_world {
                        close_window(hwnd);
                        // Si le jeu ne se ferme pas de lui-même, on l'arrête.
                        tokio::time::sleep(std::time::Duration::from_secs(6)).await;
                        let _ = kill_tx.send(());
                        break;
                    }
                }
            });
        }
    }
    #[cfg(not(windows))]
    drop(kill_tx);

    let app_exit = app.clone();
    let instance_id_exit = instance.id.clone();
    let started = std::time::Instant::now();
    tokio::spawn(async move {
        let status = tokio::select! {
            s = child.wait() => s.ok(),
            Ok(()) = &mut kill_rx => {
                let _ = child.kill().await;
                child.wait().await.ok()
            }
        };
        let _ = crate::instances::add_playtime(&instance_id_exit, started.elapsed().as_secs());
        let _ = app_exit.emit(
            "game-exited",
            GameExited {
                instance_id: instance_id_exit,
                code: status.and_then(|s| s.code()),
            },
        );
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::supports_quick_play;

    #[test]
    fn picks_join_arguments_by_version() {
        assert!(supports_quick_play("1.21.11"));
        assert!(supports_quick_play("1.20"));
        assert!(supports_quick_play("26.2"));
        assert!(supports_quick_play("24w10a"));
        assert!(!supports_quick_play("1.19.4"));
        assert!(!supports_quick_play("1.8.9"));
        assert!(!supports_quick_play("22w03a"));
    }
}
