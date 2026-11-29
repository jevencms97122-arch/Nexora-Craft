mod accounts;
mod antivirus;
mod ai;
mod auth;
mod backups;
mod callback;
mod commands;
mod content;
mod download;
mod error;
mod favorites;
mod imports;
mod instances;
mod media;
mod java;
mod minecraft;
mod modrinth;
mod music;
mod nexora_music;
mod paths;
mod screenshots;
mod servers;
mod session;
mod settings;
mod share;
mod skins;
mod state;
mod system;
mod together;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    paths::ensure_dirs().expect("impossible de créer le dossier de données de l'application");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState::default())
        .setup(|app| {
            callback::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_instances,
            commands::create_instance,
            commands::update_instance,
            commands::delete_instance,
            commands::set_instance_image,
            commands::list_mc_versions,
            commands::list_accounts,
            commands::set_active_account,
            commands::remove_account,
            commands::login_microsoft,
            commands::create_offline_account,
            commands::set_skin,
            commands::clear_skin,
            commands::get_local_skin,
            commands::browse_skins,
            commands::lookup_player_skin,
            commands::apply_remote_skin,
            commands::get_settings,
            commands::save_settings,
            commands::set_background_image,
            commands::clear_background_image,
            commands::launch_instance,
            commands::search_modrinth,
            commands::get_modrinth_project,
            commands::list_installed_content,
            commands::install_content,
            commands::remove_content,
            commands::list_content_versions,
            commands::install_modpack,
            commands::list_favorites,
            commands::add_favorite,
            commands::remove_favorite,
            commands::start_together,
            commands::stop_together,
            commands::is_together_running,
            commands::save_together_port,
            commands::check_content_updates,
            commands::update_content,
            commands::set_content_enabled,
            commands::list_servers,
            commands::add_server,
            commands::remove_server,
            commands::set_server_instance,
            commands::ping_server,
            commands::ensure_official_instance,
            commands::shield_exe_path,
            commands::add_shield_defender_exclusion,
            commands::open_avast,
            commands::analyze_crash_with_ai,
            commands::list_screenshots,
            commands::delete_screenshot,
            commands::open_screenshot,
            commands::open_screenshots_folder,
            commands::export_instance_code,
            commands::preview_instance_code,
            commands::import_instance_code,
            commands::list_wardrobe,
            commands::list_game_music,
            commands::nexora_music_catalog,
            commands::download_nexora_song,
            commands::remove_nexora_song,
            commands::list_nexora_songs,
            commands::set_nexora_songs_enabled,
            commands::other_media_playing,
            commands::session_get,
            commands::session_set,
            commands::session_remove,
            commands::open_curseforge,
            commands::scan_downloads,
            commands::inspect_download,
            commands::install_download,
            commands::recent_downloads,
            commands::list_nexora_content,
            commands::inspect_picked,
            commands::install_picked,
            commands::remove_wardrobe_skin,
            commands::apply_wardrobe_skin,
            commands::duplicate_instance,
            commands::change_instance_version,
            commands::open_instance_folder,
            commands::list_worlds,
            commands::list_backups,
            commands::backup_world,
            commands::restore_backup,
            commands::delete_backup,
            commands::export_instance_mrpack,
            commands::system_memory_mb,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
