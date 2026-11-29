import { invoke } from "@tauri-apps/api/core";
import type {
  Account,
  AccountsFile,
  AiReport,
  CatalogSong,
  LocalSong,
  Backup,
  ExportSummary,
  World,
  ContentType,
  ContentUpdate,
  DownloadedFile,
  ProjectDetails,
  ImportedFile,
  ImportResult,
  InstallResult,
  Screenshot,
  Server,
  ServerStatus,
  SharedInstance,
  WardrobeSkin,
  Favorite,
  Instance,
  InstalledContent,
  Loader,
  ModrinthSearchResponse,
  NewInstance,
  ProjectVersion,
  RemoteSkin,
  Renderer,
  Settings,
  SkinPage,
  VersionManifest,
} from "./types";

export const api = {
  listInstances: () => invoke<Instance[]>("list_instances"),
  createInstance: (newInstance: NewInstance) =>
    invoke<Instance>("create_instance", { newInstance }),
  updateInstance: (instance: Instance) =>
    invoke<Instance>("update_instance", { instance }),
  deleteInstance: (id: string) => invoke<void>("delete_instance", { id }),
  /// Icône ou bannière personnalisée ; `path` nul retire l'image.
  setInstanceImage: (instanceId: string, kind: "icon" | "banner", path: string | null) =>
    invoke<Instance>("set_instance_image", { instanceId, kind, path }),

  /// Copie d'une instance ; les mondes ne sont recopiés que si `withWorlds`.
  duplicateInstance: (instanceId: string, name: string, withWorlds: boolean) =>
    invoke<Instance>("duplicate_instance", { instanceId, name, withWorlds }),
  /// Change la version de Minecraft et/ou le loader ; les mondes sont sauvegardés avant.
  changeInstanceVersion: (instanceId: string, mcVersion: string, loader: Loader) =>
    invoke<Instance>("change_instance_version", { instanceId, mcVersion, loader }),
  /// Ouvre le dossier de l'instance, un de ses sous-dossiers, ou celui de ses sauvegardes.
  openInstanceFolder: (instanceId: string, sub?: string) =>
    invoke<void>("open_instance_folder", { instanceId, sub: sub ?? null }),

  listWorlds: (instanceId: string) => invoke<World[]>("list_worlds", { instanceId }),
  listBackups: (instanceId: string) => invoke<Backup[]>("list_backups", { instanceId }),
  backupWorld: (instanceId: string, world: string) => invoke<Backup>("backup_world", { instanceId, world }),
  restoreBackup: (instanceId: string, fileName: string) => invoke<void>("restore_backup", { instanceId, fileName }),
  deleteBackup: (instanceId: string, fileName: string) => invoke<void>("delete_backup", { instanceId, fileName }),

  /// Exporte l'instance en `.mrpack` (format Modrinth) vers `dest`.
  exportInstanceMrpack: (instanceId: string, dest: string) =>
    invoke<ExportSummary>("export_instance_mrpack", { instanceId, dest }),

  /// Le catalogue de Nexora Music.
  nexoraMusicCatalog: () => invoke<CatalogSong[]>("nexora_music_catalog"),
  /// Télécharge un morceau (avancement par l'événement « music-download »).
  downloadNexoraSong: (id: string) => invoke<LocalSong>("download_nexora_song", { id }),
  removeNexoraSong: (id: string) => invoke<void>("remove_nexora_song", { id }),
  /// Les morceaux de Nexora Music déjà téléchargés.
  listNexoraSongs: () => invoke<LocalSong[]>("list_nexora_songs"),
  setNexoraSongsEnabled: (ids: string[], enabled: boolean) => invoke<void>("set_nexora_songs_enabled", { ids, enabled }),

  /// Mémoire vive totale du PC, en Mo (nul si illisible).
  systemMemoryMb: () => invoke<number | null>("system_memory_mb"),

  listMcVersions: () => invoke<VersionManifest>("list_mc_versions"),

  listAccounts: () => invoke<AccountsFile>("list_accounts"),
  setActiveAccount: (uuid: string) =>
    invoke<AccountsFile>("set_active_account", { uuid }),
  removeAccount: (uuid: string) =>
    invoke<AccountsFile>("remove_account", { uuid }),
  loginMicrosoft: () => invoke<Account>("login_microsoft"),
  createOfflineAccount: (username: string) =>
    invoke<Account>("create_offline_account", { username }),

  setSkin: (path: string, variant: "classic" | "slim") =>
    invoke<void>("set_skin", { path, variant }),
  clearSkin: () => invoke<void>("clear_skin"),
  browseSkins: (after: string | null) => invoke<SkinPage>("browse_skins", { after }),
  lookupPlayerSkin: (username: string) =>
    invoke<RemoteSkin>("lookup_player_skin", { username }),
  applyRemoteSkin: (url: string, variant: "classic" | "slim") =>
    invoke<void>("apply_remote_skin", { url, variant }),
  getLocalSkin: (uuid: string) => invoke<string | null>("get_local_skin", { uuid }),

  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) =>
    invoke<void>("save_settings", { settings }),
  setBackgroundImage: (path: string) =>
    invoke<string>("set_background_image", { path }),
  clearBackgroundImage: () => invoke<void>("clear_background_image"),

  /// `server` : adresse à rejoindre automatiquement au démarrage du jeu.
  launchInstance: (instanceId: string, server?: string | null) =>
    invoke<void>("launch_instance", { instanceId, server: server ?? null }),

  /// Fiche complète d'un projet Modrinth, par identifiant ou par nom court.
  getModrinthProject: (projectId: string) => invoke<ProjectDetails>("get_modrinth_project", { projectId }),

  searchModrinth: (params: {
    query: string;
    contentType: ContentType;
    mcVersion?: string | null;
    loader?: string | null;
    /// Nombre de résultats à sauter (pagination, 30 résultats par page).
    offset?: number;
  }) =>
    invoke<ModrinthSearchResponse>("search_modrinth", {
      query: params.query,
      contentType: params.contentType,
      mcVersion: params.mcVersion ?? null,
      loader: params.loader ?? null,
      offset: params.offset ?? 0,
    }),

  listContentVersions: (projectId: string) =>
    invoke<ProjectVersion[]>("list_content_versions", { projectId }),

  listInstalledContent: (instanceId: string) =>
    invoke<InstalledContent[]>("list_installed_content", { instanceId }),

  installContent: (params: {
    instanceId: string;
    projectId: string;
    versionId: string;
    title: string;
    iconUrl: string | null;
    contentType: ContentType;
  }) =>
    invoke<InstallResult>("install_content", {
      instanceId: params.instanceId,
      projectId: params.projectId,
      versionId: params.versionId,
      title: params.title,
      iconUrl: params.iconUrl,
      contentType: params.contentType,
    }),

  removeContent: (instanceId: string, projectId: string) =>
    invoke<void>("remove_content", { instanceId, projectId }),

  installModpack: (params: { projectId: string; versionId: string; instanceName: string; iconUrl?: string | null }) =>
    invoke<Instance>("install_modpack", {
      projectId: params.projectId,
      versionId: params.versionId,
      instanceName: params.instanceName,
      iconUrl: params.iconUrl ?? null,
    }),

  listFavorites: () => invoke<Favorite[]>("list_favorites"),
  addFavorite: (params: {
    projectId: string;
    title: string;
    iconUrl: string | null;
    contentType: ContentType;
  }) =>
    invoke<Favorite[]>("add_favorite", {
      projectId: params.projectId,
      title: params.title,
      iconUrl: params.iconUrl,
      contentType: params.contentType,
    }),
  removeFavorite: (projectId: string) => invoke<Favorite[]>("remove_favorite", { projectId }),

  checkContentUpdates: (instanceId: string) =>
    invoke<ContentUpdate[]>("check_content_updates", { instanceId }),
  /// Met à jour un contenu, ou tous si `projectId` est omis. Retourne le nombre de mises à jour.
  updateContent: (instanceId: string, projectId?: string) =>
    invoke<number>("update_content", { instanceId, projectId: projectId ?? null }),
  setContentEnabled: (instanceId: string, projectId: string, enabled: boolean) =>
    invoke<InstalledContent[]>("set_content_enabled", { instanceId, projectId, enabled }),

  listServers: () => invoke<Server[]>("list_servers"),
  addServer: (name: string, address: string) => invoke<Server[]>("add_server", { name, address }),
  removeServer: (id: string) => invoke<Server[]>("remove_server", { id }),
  setServerInstance: (id: string, instanceId: string | null) =>
    invoke<Server[]>("set_server_instance", { id, instanceId }),
  /// Chemin de NexoraShield.exe (à coller dans les exceptions d'un antivirus).
  shieldExePath: () => invoke<string | null>("shield_exe_path"),
  /// Ajoute Nexora Shield aux exclusions de Windows Defender, après la confirmation de Windows.
  addShieldDefenderExclusion: () => invoke<void>("add_shield_defender_exclusion"),
  openAvast: () => invoke<void>("open_avast"),
  /// Instance réservée au serveur officiel, créée à la bonne version au premier appel.
  /// Instance du serveur officiel pour ce rendu (OpenGL par défaut, ou Vulkan avec VulkanMod).
  ensureOfficialInstance: (renderer: Renderer = "opengl") => invoke<Instance>("ensure_official_instance", { renderer }),
  pingServer: (address: string) => invoke<ServerStatus>("ping_server", { address }),

  listScreenshots: () => invoke<Screenshot[]>("list_screenshots"),
  deleteScreenshot: (path: string) => invoke<void>("delete_screenshot", { path }),
  openScreenshot: (path: string) => invoke<void>("open_screenshot", { path }),
  openScreenshotsFolder: (instanceId: string) =>
    invoke<void>("open_screenshots_folder", { instanceId }),

  exportInstanceCode: (instanceId: string) => invoke<string>("export_instance_code", { instanceId }),
  previewInstanceCode: (code: string) => invoke<SharedInstance>("preview_instance_code", { code }),
  importInstanceCode: (code: string, name: string) =>
    invoke<ImportResult>("import_instance_code", { code, name }),

  listWardrobe: () => invoke<WardrobeSkin[]>("list_wardrobe"),
  /// Ouvre CurseForge dans une fenêtre du launcher.
  openCurseForge: () => invoke<void>("open_curseforge"),
  /// Une autre application (musique, vidéo YouTube...) joue du son sur le PC.
  otherMediaPlaying: () => invoke<boolean>("other_media_playing"),
  /// Fichiers .jar/.zip apparus dans Téléchargements depuis `sinceMs`.
  scanDownloads: (sinceMs: number) => invoke<DownloadedFile[]>("scan_downloads", { sinceMs }),
  inspectDownload: (path: string) => invoke<ImportedFile>("inspect_download", { path }),
  installDownload: (path: string, instanceId: string) => invoke<InstalledContent>("install_download", { path, instanceId }),
  /// Mods, packs et shaders fournis par Nexora, avec leur compatibilité par instance.
  nexoraContent: () => invoke<ImportedFile[]>("list_nexora_content"),
  /// Fichiers récents de Téléchargements, à proposer à l'import.
  recentDownloads: () => invoke<DownloadedFile[]>("recent_downloads"),
  /// Fichier choisi à la main (sélecteur ou glisser-déposer), où qu'il soit sur le disque.
  inspectPicked: (path: string) => invoke<ImportedFile>("inspect_picked", { path }),
  installPicked: (path: string, instanceId: string) => invoke<InstalledContent>("install_picked", { path, instanceId }),
  /// Musiques trouvées dans les fichiers du jeu déjà téléchargés.
  listGameMusic: () => invoke<{ id: string; name: string; path: string }[]>("list_game_music"),
  removeWardrobeSkin: (id: string) => invoke<void>("remove_wardrobe_skin", { id }),
  applyWardrobeSkin: (id: string) => invoke<void>("apply_wardrobe_skin", { id }),

  /// Analyse par IA via le relais. Les journaux sont anonymisés par le backend avant l'envoi.
  analyzeCrashWithAi: (instanceId: string | null, logs: string[]) =>
    invoke<AiReport>("analyze_crash_with_ai", { instanceId, logs }),

  startTogether: () => invoke<void>("start_together"),
  stopTogether: () => invoke<void>("stop_together"),
  isTogetherRunning: () => invoke<boolean>("is_together_running"),
  saveTogetherPort: (port: number) => invoke<void>("save_together_port", { port }),
};
