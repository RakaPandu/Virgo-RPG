use std::path::Path;
use tauri::{Manager, State};
use tokio::sync::Mutex;
use virgo_core::ai_gm::ModelOption;
use virgo_core::cloudflare::{dir_size_bytes, CloudflareImageClient};
use virgo_core::models::{
    AppConfig, EquipmentSlot, FlowchartData, GameStateSnapshot, ModuleProgress, ModuleSummary,
    SaveSummary, StoryModule,
};
use virgo_core::{ImportResult, VirgoEngine};

struct AppState {
    engine: Mutex<VirgoEngine>,
    img_client: CloudflareImageClient,
}

fn map_err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[tauri::command]
async fn list_modules(state: State<'_, AppState>) -> Result<Vec<ModuleSummary>, String> {
    state.engine.lock().await.list_modules().map_err(map_err)
}

#[tauri::command]
async fn get_module(
    state: State<'_, AppState>,
    module_id: String,
) -> Result<StoryModule, String> {
    state
        .engine
        .lock()
        .await
        .get_module(&module_id)
        .map_err(map_err)
}

#[tauri::command]
async fn import_zip_base64(
    state: State<'_, AppState>,
    data_base64: String,
) -> Result<ImportResult, String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64.trim())
        .map_err(map_err)?;
    state
        .engine
        .lock()
        .await
        .import_zip_bytes(&bytes)
        .map_err(map_err)
}

#[tauri::command]
async fn import_zip_module(
    state: State<'_, AppState>,
    path: String,
) -> Result<ImportResult, String> {
    state
        .engine
        .lock()
        .await
        .import_zip(Path::new(&path))
        .map_err(map_err)
}

#[tauri::command]
async fn list_saves(
    state: State<'_, AppState>,
    module_id: String,
) -> Result<Vec<SaveSummary>, String> {
    state
        .engine
        .lock()
        .await
        .list_saves(&module_id)
        .map_err(map_err)
}

#[tauri::command]
async fn start_new_game(
    state: State<'_, AppState>,
    module_id: String,
    background_id: String,
    character_name: String,
    slot_name: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .start_new_game(&module_id, &background_id, &character_name, &slot_name)
        .map_err(map_err)
}

#[tauri::command]
async fn load_game(
    state: State<'_, AppState>,
    save_id: String,
) -> Result<GameStateSnapshot, String> {
    state.engine.lock().await.load_game(&save_id).map_err(map_err)
}

#[tauri::command]
async fn delete_save(state: State<'_, AppState>, save_id: String) -> Result<(), String> {
    state
        .engine
        .lock()
        .await
        .db
        .delete_save(&save_id)
        .map_err(map_err)
}

#[tauri::command]
async fn choose_option(
    state: State<'_, AppState>,
    save_id: String,
    choice_id: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .choose_option(&save_id, &choice_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn submit_free_text(
    state: State<'_, AppState>,
    save_id: String,
    action_text: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .submit_free_text(&save_id, &action_text)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn combat_action(
    state: State<'_, AppState>,
    save_id: String,
    action: String,
    item_id: Option<String>,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .combat_action(&save_id, &action, item_id.as_deref())
        .map_err(map_err)
}

#[tauri::command]
async fn equip_item(
    state: State<'_, AppState>,
    save_id: String,
    item_id: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .equip(&save_id, &item_id)
        .map_err(map_err)
}

#[tauri::command]
async fn unequip_slot(
    state: State<'_, AppState>,
    save_id: String,
    slot: EquipmentSlot,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .unequip(&save_id, slot)
        .map_err(map_err)
}

#[tauri::command]
async fn use_item(
    state: State<'_, AppState>,
    save_id: String,
    item_id: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .use_item(&save_id, &item_id)
        .map_err(map_err)
}

#[tauri::command]
async fn dismiss_ending(
    state: State<'_, AppState>,
    save_id: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .dismiss_ending(&save_id)
        .map_err(map_err)
}

#[tauri::command]
async fn reload_checkpoint(
    state: State<'_, AppState>,
    save_id: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .reload_checkpoint(&save_id)
        .map_err(map_err)
}

#[tauri::command]
async fn toggle_pin_memory(
    state: State<'_, AppState>,
    save_id: String,
    text: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .toggle_pin_memory(&save_id, &text)
        .map_err(map_err)
}

#[tauri::command]
async fn buy_item(
    state: State<'_, AppState>,
    save_id: String,
    item_id: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .buy_item(&save_id, &item_id)
        .map_err(map_err)
}

#[tauri::command]
async fn sell_item(
    state: State<'_, AppState>,
    save_id: String,
    item_id: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .sell_item(&save_id, &item_id)
        .map_err(map_err)
}

#[tauri::command]
async fn undo_last_turn(
    state: State<'_, AppState>,
    save_id: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .undo_last_turn(&save_id)
        .map_err(map_err)
}

#[tauri::command]
async fn spend_stat_point(
    state: State<'_, AppState>,
    save_id: String,
    stat: virgo_core::models::StatKind,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .spend_stat_point(&save_id, stat)
        .map_err(map_err)
}

#[tauri::command]
async fn spend_hero_point_reroll(
    state: State<'_, AppState>,
    save_id: String,
    stat_label: String,
    stat_mod: i32,
    equip_bonus: i32,
    target_dc: i32,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .spend_hero_point_reroll(&save_id, &stat_label, stat_mod, equip_bonus, target_dc)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn fork_save(
    state: State<'_, AppState>,
    source_save_id: String,
    new_slot_name: String,
) -> Result<String, String> {
    state
        .engine
        .lock()
        .await
        .fork_save(&source_save_id, &new_slot_name)
        .map_err(map_err)
}

#[tauri::command]
async fn get_module_progress(
    state: State<'_, AppState>,
    module_id: String,
) -> Result<ModuleProgress, String> {
    state
        .engine
        .lock()
        .await
        .get_module_progress(&module_id)
        .map_err(map_err)
}

#[tauri::command]
async fn get_module_flowchart(
    state: State<'_, AppState>,
    module_id: String,
) -> Result<FlowchartData, String> {
    state
        .engine
        .lock()
        .await
        .get_module_flowchart(&module_id)
        .map_err(map_err)
}

#[tauri::command]
async fn fork_from_branch(
    state: State<'_, AppState>,
    module_id: String,
    scene_id: String,
    new_slot_name: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .fork_from_branch(&module_id, &scene_id, &new_slot_name)
        .map_err(map_err)
}

#[tauri::command]
async fn survive_with_price(
    state: State<'_, AppState>,
    save_id: String,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .survive_with_price(&save_id)
        .map_err(map_err)
}

#[tauri::command]
async fn set_offline_mode(
    state: State<'_, AppState>,
    save_id: String,
    offline: bool,
) -> Result<GameStateSnapshot, String> {
    state
        .engine
        .lock()
        .await
        .set_offline_mode(&save_id, offline)
        .map_err(map_err)
}

#[tauri::command]
async fn get_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    state.engine.lock().await.get_config().map_err(map_err)
}

#[tauri::command]
async fn save_config(state: State<'_, AppState>, config: AppConfig) -> Result<(), String> {
    state
        .engine
        .lock()
        .await
        .save_config(&config)
        .map_err(map_err)
}

#[tauri::command]
async fn list_available_models(
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<Vec<ModelOption>, String> {
    let client = &state.engine.lock().await.ai_client;
    // Clone HTTP work outside? Wait — keep it simple: AiGmClient is stateless & fast.
    client.list_models(&config).await.map_err(map_err)
}

#[tauri::command]
async fn test_llm_connection(state: State<'_, AppState>) -> Result<String, String> {
    let eng = state.engine.lock().await;
    let cfg = eng.get_config().map_err(map_err)?;
    eng.ai_client.test_connection(&cfg).await.map_err(map_err)
}

#[tauri::command]
async fn resolve_module_asset(
    state: State<'_, AppState>,
    module_id: String,
    rel_stem: String,
) -> Result<Option<String>, String> {
    let module_path = state
        .engine
        .lock()
        .await
        .db
        .get_module_path(&module_id)
        .map_err(map_err)?;
    let base = Path::new(&module_path).join("assets");
    for ext in ["jpg", "jpeg", "png", "webp"] {
        let candidate = base.join(format!("{rel_stem}.{ext}"));
        if candidate.is_file() {
            return Ok(Some(candidate.to_string_lossy().to_string()));
        }
    }
    Ok(None)
}

#[tauri::command]
async fn generate_scene_art(
    state: State<'_, AppState>,
    module_id: String,
    prompt: String,
) -> Result<String, String> {
    let (cfg, cache_dir) = {
        let eng = state.engine.lock().await;
        (eng.get_config().map_err(map_err)?, eng.cache_dir.clone())
    };
    let path = state
        .img_client
        .generate_and_cache(
            &cfg.cloudflare_account_id,
            &cfg.cloudflare_api_token,
            &cfg.cloudflare_model,
            &prompt,
            &cache_dir,
            &module_id,
        )
        .await
        .map_err(map_err)?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
async fn get_image_cache_size(state: State<'_, AppState>) -> Result<u64, String> {
    let cache_dir = state.engine.lock().await.cache_dir.clone();
    Ok(dir_size_bytes(&cache_dir))
}

#[tauri::command]
async fn clear_image_cache(state: State<'_, AppState>) -> Result<(), String> {
    let cache_dir = state.engine.lock().await.cache_dir.clone();
    if cache_dir.exists() {
        std::fs::remove_dir_all(&cache_dir).map_err(map_err)?;
        std::fs::create_dir_all(&cache_dir).map_err(map_err)?;
    }
    Ok(())
}

/// Embeds the starter campaign so first-launch seeding works reliably on Android
/// (where Tauri `resource_dir()` points inside the APK archive rather than a normal directory).
fn seed_bundled_starter(engine: &mut VirgoEngine, data_dir: &Path) {
    let dest = data_dir.join("modules").join("ashfall-citadel");
    let files: &[(&str, &[u8])] = &[
        ("manifest.md", include_bytes!("../../starter-campaigns/ashfall-citadel/manifest.md")),
        ("world.md", include_bytes!("../../starter-campaigns/ashfall-citadel/world.md")),
        ("backgrounds.md", include_bytes!("../../starter-campaigns/ashfall-citadel/backgrounds.md")),
        ("npcs.md", include_bytes!("../../starter-campaigns/ashfall-citadel/npcs.md")),
        ("items.md", include_bytes!("../../starter-campaigns/ashfall-citadel/items.md")),
        ("flags.md", include_bytes!("../../starter-campaigns/ashfall-citadel/flags.md")),
        ("chapters/01_prologue.md", include_bytes!("../../starter-campaigns/ashfall-citadel/chapters/01_prologue.md")),
        ("assets/cover.jpg", include_bytes!("../../starter-campaigns/ashfall-citadel/assets/cover.jpg")),
        ("assets/portraits/bg_exiled_knight.jpg", include_bytes!("../../starter-campaigns/ashfall-citadel/assets/portraits/bg_exiled_knight.jpg")),
        ("assets/portraits/bg_ash_scholar.jpg", include_bytes!("../../starter-campaigns/ashfall-citadel/assets/portraits/bg_ash_scholar.jpg")),
        ("assets/scenes/ch01_gate.jpg", include_bytes!("../../starter-campaigns/ashfall-citadel/assets/scenes/ch01_gate.jpg")),
    ];
    for (rel, bytes) in files {
        let out = dest.join(rel);
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&out, bytes);
    }
    let _ = engine.import_dir(&dest);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app_data_dir");
            let mut engine = VirgoEngine::new(&data_dir).expect("failed to init VirgoEngine");

            // Seed bundled starter campaign on first launch if Library is empty.
            if engine.list_modules().map(|m| m.is_empty()).unwrap_or(true) {
                seed_bundled_starter(&mut engine, &data_dir);
            }

            app.manage(AppState {
                engine: Mutex::new(engine),
                img_client: CloudflareImageClient::new(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_modules,
            get_module,
            import_zip_base64,
            import_zip_module,
            list_saves,
            start_new_game,
            load_game,
            delete_save,
            choose_option,
            submit_free_text,
            combat_action,
            equip_item,
            unequip_slot,
            use_item,
            dismiss_ending,
            reload_checkpoint,
            toggle_pin_memory,
            buy_item,
            sell_item,
            undo_last_turn,
            spend_stat_point,
            spend_hero_point_reroll,
            fork_save,
            get_module_progress,
            get_module_flowchart,
            fork_from_branch,
            survive_with_price,
            set_offline_mode,
            get_config,
            save_config,
            list_available_models,
            test_llm_connection,
            resolve_module_asset,
            generate_scene_art,
            get_image_cache_size,
            clear_image_cache,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Virgo");
}
