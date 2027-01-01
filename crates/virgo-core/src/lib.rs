pub mod ai_gm;
pub mod cartridge;
pub mod cloudflare;
pub mod db;
pub mod dice;
pub mod error;
pub mod expr;
pub mod models;
pub mod rules;

use crate::ai_gm::AiGmClient;
use crate::cartridge::{extract_zip_module, load_module_from_dir};
use crate::db::{Database, StoredSave};
use crate::dice::{roll_d20_check, DiceRollResult, RollMode};
use crate::error::VirgoError;
use crate::expr::EvalContext;
use crate::models::{
    AppConfig, CharacterState, CombatState, EffectOp, EquipmentSlot, FlagType, FlagValue,
    FlowchartData, FlowchartEdge, FlowchartNode, GameStateSnapshot, InventoryEntry, ModuleProgress,
    ModuleSummary, NpcDialogueLine, SaveSummary, StatKind, StoryArcPhase, StoryModule,
    TurnLogEntry, UnlockedEndingRecord, ValidationIssue, VisibleFlagState,
};
use crate::rules::{
    add_item_to_inventory, apply_effects, award_xp, buy_item as rule_buy_item,
    compute_day_time, compute_derived_stats, dc_bounds, equip_item, inventory_used, next_level_xp,
    proficiency_bonus, resolve_choices, resolve_combat_flee, resolve_player_attack,
    sell_item as rule_sell_item, unequip_slot, use_consumable, CombatOutcome,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub module_id: String,
    pub title: String,
    pub issues: Vec<ValidationIssue>,
    pub gemini_fix_prompt: Option<String>,
}

/// High-level facade coordinating SQLite, modules, rules, AI GM, and image cache.
pub struct VirgoEngine {
    pub db: Database,
    pub data_dir: PathBuf,
    pub modules_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub ai_client: AiGmClient,
    module_cache: std::collections::HashMap<String, StoryModule>,
}

impl VirgoEngine {
    pub fn new(data_dir: &Path) -> Result<Self, VirgoError> {
        let modules_dir = data_dir.join("modules");
        let cache_dir = data_dir.join("image_cache");
        std::fs::create_dir_all(&modules_dir)?;
        std::fs::create_dir_all(&cache_dir)?;
        let db = Database::open(&data_dir.join("virgo.db"))?;
        Ok(Self {
            db,
            data_dir: data_dir.to_path_buf(),
            modules_dir,
            cache_dir,
            ai_client: AiGmClient::new(),
            module_cache: std::collections::HashMap::new(),
        })
    }

    pub fn import_zip_bytes(&mut self, bytes: &[u8]) -> Result<ImportResult, VirgoError> {
        let tmp_dir = self
            .data_dir
            .join(format!("_import_{}", Uuid::new_v4().simple()));
        cartridge::extract_zip_bytes(bytes, &tmp_dir)?;

        let root_dir = find_manifest_root(&tmp_dir).unwrap_or_else(|| tmp_dir.clone());
        let (module, issues) = match load_module_from_dir(&root_dir) {
            Ok(res) => res,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                return Err(e);
            }
        };

        let fix_prompt = if issues.is_empty() {
            None
        } else {
            Some(cartridge::format_gemini_fix_prompt(&issues))
        };

        let dest = self.modules_dir.join(&module.manifest.id);
        if dest.exists() {
            let _ = std::fs::remove_dir_all(&dest);
        }
        std::fs::rename(&root_dir, &dest).or_else(|_| copy_dir_all(&root_dir, &dest))?;
        let _ = std::fs::remove_dir_all(&tmp_dir);

        self.db.upsert_module(
            &module.manifest.id,
            &module.manifest.title,
            &module.manifest.version,
            &module.manifest.author,
            &module.manifest.genre,
            &module.manifest.accent_color,
            &module.manifest.synopsis,
            &dest.to_string_lossy(),
        )?;
        let id = module.manifest.id.clone();
        let title = module.manifest.title.clone();
        self.module_cache.insert(id.clone(), module);

        Ok(ImportResult {
            module_id: id,
            title,
            issues,
            gemini_fix_prompt: fix_prompt,
        })
    }

    pub fn import_zip(&mut self, zip_path: &Path) -> Result<ImportResult, VirgoError> {
        let tmp_dir = self
            .data_dir
            .join(format!("_import_{}", Uuid::new_v4().simple()));
        extract_zip_module(zip_path, &tmp_dir)?;

        // Handle zips that wrap files in a single top-level folder.
        let root_dir = find_manifest_root(&tmp_dir).unwrap_or_else(|| tmp_dir.clone());
        let (module, issues) = match load_module_from_dir(&root_dir) {
            Ok(res) => res,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                return Err(e);
            }
        };

        let fix_prompt = if issues.is_empty() {
            None
        } else {
            Some(cartridge::format_gemini_fix_prompt(&issues))
        };

        let dest = self.modules_dir.join(&module.manifest.id);
        if dest.exists() {
            let _ = std::fs::remove_dir_all(&dest);
        }
        std::fs::rename(&root_dir, &dest).or_else(|_| copy_dir_all(&root_dir, &dest))?;
        let _ = std::fs::remove_dir_all(&tmp_dir);

        self.db.upsert_module(
            &module.manifest.id,
            &module.manifest.title,
            &module.manifest.version,
            &module.manifest.author,
            &module.manifest.genre,
            &module.manifest.accent_color,
            &module.manifest.synopsis,
            &dest.to_string_lossy(),
        )?;
        let id = module.manifest.id.clone();
        let title = module.manifest.title.clone();
        self.module_cache.insert(id.clone(), module);

        Ok(ImportResult {
            module_id: id,
            title,
            issues,
            gemini_fix_prompt: fix_prompt,
        })
    }

    pub fn import_dir(&mut self, dir: &Path) -> Result<ImportResult, VirgoError> {
        let (module, issues) = load_module_from_dir(dir)?;
        let fix_prompt = if issues.is_empty() {
            None
        } else {
            Some(cartridge::format_gemini_fix_prompt(&issues))
        };
        let dest = self.modules_dir.join(&module.manifest.id);
        if dest != dir {
            if dest.exists() {
                let _ = std::fs::remove_dir_all(&dest);
            }
            copy_dir_all(dir, &dest)?;
        }
        self.db.upsert_module(
            &module.manifest.id,
            &module.manifest.title,
            &module.manifest.version,
            &module.manifest.author,
            &module.manifest.genre,
            &module.manifest.accent_color,
            &module.manifest.synopsis,
            &dest.to_string_lossy(),
        )?;
        let id = module.manifest.id.clone();
        let title = module.manifest.title.clone();
        self.module_cache.insert(id.clone(), module);

        Ok(ImportResult {
            module_id: id,
            title,
            issues,
            gemini_fix_prompt: fix_prompt,
        })
    }

    pub fn list_modules(&self) -> Result<Vec<ModuleSummary>, VirgoError> {
        self.db.list_modules()
    }

    pub fn list_saves(&self, module_id: &str) -> Result<Vec<SaveSummary>, VirgoError> {
        self.db.list_saves(module_id)
    }

    pub fn get_module(&mut self, module_id: &str) -> Result<StoryModule, VirgoError> {
        if let Some(m) = self.module_cache.get(module_id) {
            return Ok(m.clone());
        }
        let path_str = self.db.get_module_path(module_id)?;
        let (module, _) = load_module_from_dir(Path::new(&path_str))?;
        self.module_cache.insert(module_id.to_string(), module.clone());
        Ok(module)
    }

    pub fn start_new_game(
        &mut self,
        module_id: &str,
        background_id: &str,
        character_name: &str,
        slot_name: &str,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let module = self.get_module(module_id)?;
        let config = self.db.load_config()?;
        let bg = module
            .backgrounds
            .iter()
            .find(|b| b.id == background_id)
            .or_else(|| module.backgrounds.first())
            .ok_or_else(|| VirgoError::InvalidInput("Module has no backgrounds".to_string()))?;

        let mut flags: BTreeMap<String, FlagValue> = module
            .flags
            .iter()
            .map(|(k, v)| (k.clone(), v.default.clone()))
            .collect();
        for (k, v) in &bg.starting_flags {
            flags.insert(k.clone(), v.clone());
        }

        let mut inventory: Vec<InventoryEntry> = Vec::new();
        for (item_id, qty) in &bg.starting_inventory {
            add_item_to_inventory(&mut inventory, item_id, *qty, &module.items);
        }

        let mut character = CharacterState {
            name: if character_name.trim().is_empty() {
                "Traveler".to_string()
            } else {
                character_name.trim().to_string()
            },
            background_id: bg.id.clone(),
            background_name: bg.name.clone(),
            portrait_prompt: bg.portrait_prompt.clone(),
            base_stats: bg.stats.clone(),
            hp: bg.max_hp,
            max_hp: bg.max_hp,
            gold: module.manifest.starting_gold,
            level: 1,
            xp: 0,
            unspent_stat_points: 0,
        };

        let start_scene_id = module.manifest.start_scene.clone();
        let start_scene = module
            .scenes
            .get(&start_scene_id)
            .ok_or_else(|| VirgoError::NotFound(format!("Start scene '{start_scene_id}' missing")))?;

        let _ = apply_effects(
            &start_scene.on_enter,
            &mut character,
            &mut inventory,
            &mut flags,
            &module,
        );

        let combat = start_scene.combat.as_ref().map(combat_from_def);
        let save_id = Uuid::new_v4().to_string();
        let stored = StoredSave {
            id: save_id.clone(),
            module_id: module_id.to_string(),
            slot_name: if slot_name.trim().is_empty() {
                format!("{} — Save", character.name)
            } else {
                slot_name.trim().to_string()
            },
            character,
            current_scene_id: start_scene_id.clone(),
            flags,
            inventory,
            equipment: bg.starting_equipment.clone(),
            combat,
            dynamic_choices: Vec::new(),
            ending_reached: None,
            checkpoint_json: None,
            hero_points: 3,
            pinned_memories: Vec::new(),
            story_summary: String::new(),
            prev_turn_json: None,
            reputation_tags: Vec::new(),
            codex: Vec::new(),
            shop_open: false,
            offline_mode: config.offline_mode_default,
            updated_at: Utc::now().to_rfc3339(),
        };
        self.db.save_game(&stored)?;

        let log = TurnLogEntry {
            id: Uuid::new_v4().to_string(),
            turn_number: 1,
            scene_id: start_scene_id,
            player_action: "Begin Chronicle".to_string(),
            narration: start_scene.narration.clone(),
            npc_dialogue: Vec::new(),
            dice_rolls: Vec::new(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.db.append_turn_log(&save_id, &log)?;
        self.record_progress(&stored, &module, 1)?;

        self.build_snapshot(&stored, &module, Vec::new())
    }

    pub fn load_game(&mut self, save_id: &str) -> Result<GameStateSnapshot, VirgoError> {
        let save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    /// Full Online choice execution: validates API key, rolls checks & effects in Rust,
    /// then invokes the live AI GM to weave an Elastic Spine novel-style narration.
    pub async fn choose_option(
        &mut self,
        save_id: &str,
        choice_id: &str,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let config = self.db.load_config()?;
        let has_key = match config.llm_provider {
            crate::models::LlmProvider::Gemini => !config.gemini_api_key.trim().is_empty(),
            crate::models::LlmProvider::OpenAiCompatible => !config.openai_base_url.trim().is_empty(),
        };
        if !has_key {
            return Err(VirgoError::AiProvider(
                "API key is missing. Open Settings to configure your AI Game Master.".to_string(),
            ));
        }

        let mut save = self.db.load_save(save_id)?;
        let prev_snapshot_json = capture_rewind_json(&save, Some(choice_id), None);
        let module = self.get_module(&save.module_id)?;
        let scene = module
            .scenes
            .get(&save.current_scene_id)
            .cloned()
            .ok_or_else(|| VirgoError::NotFound("Current scene missing".to_string()))?;

        let (eff_stats, equip_bonuses, ac) =
            compute_derived_stats(&save.character, &save.equipment, &module.items);

        let mut dice_rolls = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        let mut check_summary = String::new();
        let turn_num = self.db.next_turn_number(&save.id)?;
        let arc_phase = StoryArcPhase::from_progress(turn_num, module.manifest.target_turns);
        let (day_number, time_of_day) = compute_day_time(turn_num);
        let (min_dc, max_dc) = dc_bounds(save.character.level);
        let prof = proficiency_bonus(save.character.level);
        let recent_logs = self.db.list_turn_logs(&save.id, 12)?;
        let karmic_mode = last_roll_failed(&recent_logs);

        let (choice_label, ending_requested) = if let Some(dyn_c) = save
            .dynamic_choices
            .iter()
            .find(|c| c.id == choice_id)
            .cloned()
        {
            if let (Some(stat), Some(raw_dc)) = (dyn_c.check_stat, dyn_c.check_dc) {
                let dc = raw_dc.clamp(min_dc, max_dc);
                let roll = roll_d20_check(
                    &format!("{} Check", stat.as_str()),
                    eff_stats.get_mod(stat),
                    equip_bonuses.get(&stat).copied().unwrap_or(0) + prof,
                    dc,
                    karmic_mode,
                );
                check_summary = format_check_summary(stat.as_str(), &roll, dc);
                dice_rolls.push(roll);
            }
            (dyn_c.label, dyn_c.is_ending)
        } else {
            let choice = scene
                .choices
                .iter()
                .find(|c| c.id == choice_id)
                .ok_or_else(|| VirgoError::NotFound(format!("Choice '{choice_id}' not found")))?;
            notes.extend(apply_effects(
                &choice.effects,
                &mut save.character,
                &mut save.inventory,
                &mut save.flags,
                &module,
            ));
            let next_scene_id = if let Some(check) = &choice.check {
                let dc = check.dc.clamp(min_dc, max_dc);
                let roll = roll_d20_check(
                    &format!("{} Check", check.stat.as_str()),
                    eff_stats.get_mod(check.stat),
                    equip_bonuses.get(&check.stat).copied().unwrap_or(0) + prof,
                    dc,
                    karmic_mode,
                );
                let passed = roll.success.unwrap_or(false) || roll.partial_success;
                check_summary = format_check_summary(check.stat.as_str(), &roll, dc);
                dice_rolls.push(roll);
                if passed {
                    notes.extend(apply_effects(
                        &choice.on_success,
                        &mut save.character,
                        &mut save.inventory,
                        &mut save.flags,
                        &module,
                    ));
                    choice
                        .success_scene
                        .clone()
                        .or_else(|| choice.next_scene.clone())
                        .unwrap_or_else(|| save.current_scene_id.clone())
                } else {
                    notes.extend(apply_effects(
                        &choice.on_failure,
                        &mut save.character,
                        &mut save.inventory,
                        &mut save.flags,
                        &module,
                    ));
                    choice
                        .failure_scene
                        .clone()
                        .or_else(|| choice.next_scene.clone())
                        .unwrap_or_else(|| save.current_scene_id.clone())
                }
            } else {
                choice
                    .next_scene
                    .clone()
                    .unwrap_or_else(|| save.current_scene_id.clone())
            };
            let _ = self.transition_scene(&mut save, &module, &next_scene_id, &mut notes)?;
            (choice.label.clone(), false)
        };

        let target_scene = module
            .scenes
            .get(&save.current_scene_id)
            .cloned()
            .ok_or_else(|| VirgoError::NotFound("Target scene missing".to_string()))?;

        let sys_prompt = AiGmClient::build_system_prompt(
            &module,
            &target_scene,
            &save.character,
            &eff_stats,
            ac,
            &save.equipment,
            &save.inventory,
            &save.flags,
            &save.pinned_memories,
            &save.story_summary,
            &save.reputation_tags,
            day_number,
            time_of_day,
            turn_num,
            arc_phase,
        );
        let action_prompt = format!(
            "Player chose: \"{}\"{}.{} Outcomes already resolved by Rust: [{}]. \
             Narrate this beat in rich Elastic Spine novel style (3–5 paragraphs, 250–450 words), \
             and generate 3–4 fresh contextual choices.",
            choice_label,
            check_summary,
            if ending_requested {
                " This is a FINALE ending choice — write a deeply satisfying epilogue and populate `ending`."
            } else {
                ""
            },
            notes.join(" ")
        );

        let ai_resp = self
            .ai_client
            .run_turn(&config, &sys_prompt, &recent_logs, &action_prompt)
            .await?;

        let check_passed = dice_rolls
            .first()
            .map(|r| r.success.unwrap_or(false) || r.partial_success)
            .unwrap_or(true);
        let validated_ops = collect_validated_ai_effects(
            &ai_resp.proposed_effects,
            &module,
            save.character.gold,
            check_passed,
        );
        notes.extend(apply_effects(
            &validated_ops,
            &mut save.character,
            &mut save.inventory,
            &mut save.flags,
            &module,
        ));

        if !ai_resp.choices.is_empty() {
            save.dynamic_choices = ai_resp.choices;
        }
        if ai_resp.ending.is_some() {
            save.ending_reached = ai_resp.ending;
        }
        save.shop_open = ai_resp.shop_open;
        if let Some(tag) = ai_resp.reputation_tag.as_deref() {
            let t = tag.trim().to_string();
            if !t.is_empty() && !save.reputation_tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                if save.reputation_tags.len() >= 8 {
                    save.reputation_tags.remove(0);
                }
                save.reputation_tags.push(t);
            }
        }
        let mut xp_gain = 5u32;
        if let Some(entry) = ai_resp.codex_entry {
            if !save.codex.iter().any(|c| c.title.eq_ignore_ascii_case(&entry.title)) {
                save.codex.push(entry);
                xp_gain += 15;
            }
        }
        if let Some(recap) = ai_resp.story_summary_update {
            if !recap.trim().is_empty() {
                save.story_summary = recap.trim().to_string();
            }
        }
        for r in &dice_rolls {
            if r.is_nat_20 {
                xp_gain += 30;
            } else if r.success == Some(true) {
                xp_gain += 15;
            } else if r.partial_success {
                xp_gain += 8;
            }
        }
        let leveled_up = award_xp(&mut save.character, xp_gain);
        if leveled_up.is_some() {
            save.hero_points = (save.hero_points + 1).min(5);
        }
        save.prev_turn_json = prev_snapshot_json;

        self.db.save_game(&save)?;

        let full_narration = if notes.is_empty() {
            ai_resp.narration
        } else {
            format!("{}\n\n{}", ai_resp.narration, notes.join(" "))
        };
        let log = TurnLogEntry {
            id: Uuid::new_v4().to_string(),
            turn_number: turn_num,
            scene_id: save.current_scene_id.clone(),
            player_action: choice_label,
            narration: full_narration,
            npc_dialogue: ai_resp.npc_dialogue,
            dice_rolls: dice_rolls.clone(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.db.append_turn_log(&save.id, &log)?;
        self.record_progress(&save, &module, turn_num)?;

        self.build_snapshot(&save, &module, dice_rolls)
    }

    /// Deterministic rule-only choice transition (used by automated tests).
    pub fn choose_option_deterministic(
        &mut self,
        save_id: &str,
        choice_id: &str,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        let scene = module
            .scenes
            .get(&save.current_scene_id)
            .cloned()
            .ok_or_else(|| VirgoError::NotFound("Current scene missing".to_string()))?;

        let choice = scene
            .choices
            .iter()
            .find(|c| c.id == choice_id)
            .ok_or_else(|| VirgoError::NotFound(format!("Choice '{choice_id}' not found")))?;

        let (eff_stats, equip_bonuses, ac) =
            compute_derived_stats(&save.character, &save.equipment, &module.items);

        let mut dice_rolls = Vec::new();
        let mut notes = apply_effects(
            &choice.effects,
            &mut save.character,
            &mut save.inventory,
            &mut save.flags,
            &module,
        );

        let next_scene_id = if let Some(check) = &choice.check {
            let stat_mod = eff_stats.get_mod(check.stat);
            let eq_b = equip_bonuses.get(&check.stat).copied().unwrap_or(0);
            let roll = roll_d20_check(
                &format!("{} Check", check.stat.as_str()),
                stat_mod,
                eq_b,
                check.dc,
                RollMode::Normal,
            );
            let passed = roll.success.unwrap_or(false);
            dice_rolls.push(roll);

            if passed {
                notes.extend(apply_effects(
                    &choice.on_success,
                    &mut save.character,
                    &mut save.inventory,
                    &mut save.flags,
                    &module,
                ));
                choice
                    .success_scene
                    .clone()
                    .or_else(|| choice.next_scene.clone())
                    .unwrap_or_else(|| save.current_scene_id.clone())
            } else {
                notes.extend(apply_effects(
                    &choice.on_failure,
                    &mut save.character,
                    &mut save.inventory,
                    &mut save.flags,
                    &module,
                ));
                choice
                    .failure_scene
                    .clone()
                    .or_else(|| choice.next_scene.clone())
                    .unwrap_or_else(|| save.current_scene_id.clone())
            }
        } else {
            choice
                .next_scene
                .clone()
                .unwrap_or_else(|| save.current_scene_id.clone())
        };

        let _ = ac;
        let narration = self.transition_scene(&mut save, &module, &next_scene_id, &mut notes)?;
        self.db.save_game(&save)?;

        let turn_num = self.db.next_turn_number(&save.id)?;
        let full_narration = if notes.is_empty() {
            narration
        } else {
            format!("{narration}\n\n{}", notes.join(" "))
        };
        let log = TurnLogEntry {
            id: Uuid::new_v4().to_string(),
            turn_number: turn_num,
            scene_id: save.current_scene_id.clone(),
            player_action: choice.label.clone(),
            narration: full_narration,
            npc_dialogue: Vec::new(),
            dice_rolls: dice_rolls.clone(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.db.append_turn_log(&save.id, &log)?;
        self.record_progress(&save, &module, turn_num)?;

        self.build_snapshot(&save, &module, dice_rolls)
    }

    pub async fn submit_free_text(
        &mut self,
        save_id: &str,
        action_text: &str,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let prev_snapshot_json = capture_rewind_json(&save, None, Some(action_text));
        let module = self.get_module(&save.module_id)?;
        let config = self.db.load_config()?;
        let has_key = match config.llm_provider {
            crate::models::LlmProvider::Gemini => !config.gemini_api_key.trim().is_empty(),
            crate::models::LlmProvider::OpenAiCompatible => !config.openai_base_url.trim().is_empty(),
        };
        if !has_key {
            return Err(VirgoError::AiProvider(
                "API key is missing. Open Settings to configure your AI Game Master.".to_string(),
            ));
        }

        let scene = module
            .scenes
            .get(&save.current_scene_id)
            .cloned()
            .ok_or_else(|| VirgoError::NotFound("Current scene missing".to_string()))?;

        let (eff_stats, equip_bonuses, ac) =
            compute_derived_stats(&save.character, &save.equipment, &module.items);
        let recent_logs = self.db.list_turn_logs(&save.id, 12)?;
        let turn_num = self.db.next_turn_number(&save.id)?;
        let arc_phase = StoryArcPhase::from_progress(turn_num, module.manifest.target_turns);
        let (day_number, time_of_day) = compute_day_time(turn_num);
        let (min_dc, max_dc) = dc_bounds(save.character.level);
        let prof = proficiency_bonus(save.character.level);
        let sys_prompt = AiGmClient::build_system_prompt(
            &module,
            &scene,
            &save.character,
            &eff_stats,
            ac,
            &save.equipment,
            &save.inventory,
            &save.flags,
            &save.pinned_memories,
            &save.story_summary,
            &save.reputation_tags,
            day_number,
            time_of_day,
            turn_num,
            arc_phase,
        );

        let ai_resp = self
            .ai_client
            .run_turn(&config, &sys_prompt, &recent_logs, action_text)
            .await?;

        let mut dice_rolls: Vec<DiceRollResult> = Vec::new();
        let mut check_passed = true;
        let karmic_mode = last_roll_failed(&recent_logs);
        if let Some(prop) = &ai_resp.proposed_check {
            let dc = prop.dc.clamp(min_dc, max_dc);
            let roll = roll_d20_check(
                &format!("{} Check", prop.stat.as_str()),
                eff_stats.get_mod(prop.stat),
                equip_bonuses.get(&prop.stat).copied().unwrap_or(0) + prof,
                dc,
                karmic_mode,
            );
            check_passed = roll.success.unwrap_or(false) || roll.partial_success;
            dice_rolls.push(roll);
        }

        // Deterministic Rust referee validation of AI-proposed effects.
        let validated_ops = collect_validated_ai_effects(
            &ai_resp.proposed_effects,
            &module,
            save.character.gold,
            check_passed,
        );

        let mut notes = apply_effects(
            &validated_ops,
            &mut save.character,
            &mut save.inventory,
            &mut save.flags,
            &module,
        );

        if let Some(target) = &ai_resp.next_scene_id {
            if check_passed && module.scenes.contains_key(target) && target != &save.current_scene_id
            {
                let _ = self.transition_scene(&mut save, &module, target, &mut notes)?;
            }
        }

        if !ai_resp.choices.is_empty() {
            save.dynamic_choices = ai_resp.choices;
        }
        if ai_resp.ending.is_some() {
            save.ending_reached = ai_resp.ending;
        }
        save.shop_open = ai_resp.shop_open;
        if let Some(tag) = ai_resp.reputation_tag.as_deref() {
            let t = tag.trim().to_string();
            if !t.is_empty() && !save.reputation_tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                if save.reputation_tags.len() >= 8 {
                    save.reputation_tags.remove(0);
                }
                save.reputation_tags.push(t);
            }
        }
        let mut xp_gain = 5u32;
        if let Some(entry) = ai_resp.codex_entry {
            if !save.codex.iter().any(|c| c.title.eq_ignore_ascii_case(&entry.title)) {
                save.codex.push(entry);
                xp_gain += 15;
            }
        }
        if let Some(recap) = ai_resp.story_summary_update {
            if !recap.trim().is_empty() {
                save.story_summary = recap.trim().to_string();
            }
        }
        for r in &dice_rolls {
            if r.is_nat_20 {
                xp_gain += 30;
            } else if r.success == Some(true) {
                xp_gain += 15;
            } else if r.partial_success {
                xp_gain += 8;
            }
        }
        let leveled_up = award_xp(&mut save.character, xp_gain);
        if leveled_up.is_some() {
            save.hero_points = (save.hero_points + 1).min(5);
        }
        save.prev_turn_json = prev_snapshot_json;

        self.db.save_game(&save)?;

        let log = TurnLogEntry {
            id: Uuid::new_v4().to_string(),
            turn_number: turn_num,
            scene_id: save.current_scene_id.clone(),
            player_action: action_text.to_string(),
            narration: if notes.is_empty() {
                ai_resp.narration
            } else {
                format!("{}\n\n{}", ai_resp.narration, notes.join(" "))
            },
            npc_dialogue: ai_resp
                .npc_dialogue
                .into_iter()
                .map(|d| NpcDialogueLine {
                    speaker: d.speaker,
                    line: d.line,
                    emotion: d.emotion,
                })
                .collect(),
            dice_rolls: dice_rolls.clone(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.db.append_turn_log(&save.id, &log)?;
        self.record_progress(&save, &module, turn_num)?;

        self.build_snapshot(&save, &module, dice_rolls)
    }

    pub fn combat_action(
        &mut self,
        save_id: &str,
        action: &str,
        item_id: Option<&str>,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        let Some(mut combat) = save.combat.clone() else {
            return Err(VirgoError::RuleViolation("Not currently in combat".to_string()));
        };

        let (eff_stats, equip_bonuses, ac) =
            compute_derived_stats(&save.character, &save.equipment, &module.items);
        let (outcome, rolls, action_label) = match action {
            "attack" => {
                let (o, r) = resolve_player_attack(
                    &mut save.character,
                    &eff_stats,
                    &equip_bonuses,
                    ac,
                    &save.equipment,
                    &module.items,
                    &mut combat,
                );
                (o, r, "Attack".to_string())
            }
            "flee" => {
                let (o, r) = resolve_combat_flee(&mut save.character, &eff_stats, ac, &mut combat);
                (o, r, "Flee".to_string())
            }
            "use_item" => {
                let iid = item_id
                    .ok_or_else(|| VirgoError::InvalidInput("Missing item_id".to_string()))?;
                let (msg, roll_opt) =
                    use_consumable(&mut save.character, &mut save.inventory, iid, &module.items)?;
                let mut r = Vec::new();
                if let Some(rl) = roll_opt {
                    r.push(rl);
                }
                (CombatOutcome::Ongoing(msg), r, format!("Used {iid}"))
            }
            other => return Err(VirgoError::InvalidInput(format!("Unknown combat action '{other}'"))),
        };

        let mut notes = Vec::new();
        let narration = match outcome {
            CombatOutcome::Ongoing(msg) => {
                save.combat = Some(combat);
                msg
            }
            CombatOutcome::Victory(msg) => {
                save.character.gold += combat.gold_reward;
                let leveled = award_xp(&mut save.character, 40);
                notes.push("Gained 40 XP.".to_string());
                if let Some(lv) = leveled {
                    save.hero_points = (save.hero_points + 1).min(5);
                    notes.push(format!("LEVEL UP! Lv. {lv} (+4 max HP, +1 Stat Point)."));
                }
                if combat.gold_reward > 0 {
                    notes.push(format!("Looted {}g.", combat.gold_reward));
                }
                for (iid, qty) in &combat.loot {
                    if module.items.contains_key(iid) {
                        add_item_to_inventory(&mut save.inventory, iid, *qty, &module.items);
                        notes.push(format!("Looted {} ×{qty}.", module.items[iid].name));
                    }
                }
                save.combat = None;
                let s = self.transition_scene(&mut save, &module, &combat.victory_scene, &mut notes)?;
                format!("{msg}\n\n{s}")
            }
            CombatOutcome::Defeat(msg) => {
                save.combat = None;
                let s = self.transition_scene(&mut save, &module, &combat.defeat_scene, &mut notes)?;
                format!("{msg}\n\n{s}")
            }
            CombatOutcome::Fled(msg) => {
                save.combat = None;
                if let Some(flee_sc) = &combat.flee_scene {
                    let s = self.transition_scene(&mut save, &module, flee_sc, &mut notes)?;
                    format!("{msg}\n\n{s}")
                } else {
                    msg
                }
            }
        };

        self.db.save_game(&save)?;
        let turn_num = self.db.next_turn_number(&save.id)?;
        let log = TurnLogEntry {
            id: Uuid::new_v4().to_string(),
            turn_number: turn_num,
            scene_id: save.current_scene_id.clone(),
            player_action: action_label,
            narration: if notes.is_empty() {
                narration
            } else {
                format!("{narration}\n\n{}", notes.join(" "))
            },
            npc_dialogue: Vec::new(),
            dice_rolls: rolls.clone(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.db.append_turn_log(&save.id, &log)?;
        self.record_progress(&save, &module, turn_num)?;

        self.build_snapshot(&save, &module, rolls)
    }

    pub fn equip(&mut self, save_id: &str, item_id: &str) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        equip_item(&mut save.inventory, &mut save.equipment, item_id, &module.items)?;
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn unequip(
        &mut self,
        save_id: &str,
        slot: EquipmentSlot,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        unequip_slot(
            &mut save.inventory,
            &mut save.equipment,
            slot,
            &module.items,
            module.manifest.inventory_mode,
            module.manifest.inventory_capacity,
        )?;
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn use_item(&mut self, save_id: &str, item_id: &str) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        let (_msg, roll_opt) =
            use_consumable(&mut save.character, &mut save.inventory, item_id, &module.items)?;
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, roll_opt.into_iter().collect())
    }

    pub fn toggle_pin_memory(
        &mut self,
        save_id: &str,
        text: &str,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        let snippet: String = text.trim().chars().take(240).collect();
        if snippet.is_empty() {
            return self.build_snapshot(&save, &module, Vec::new());
        }
        if let Some(pos) = save.pinned_memories.iter().position(|p| p == &snippet) {
            save.pinned_memories.remove(pos);
        } else {
            if save.pinned_memories.len() >= 6 {
                save.pinned_memories.remove(0);
            }
            save.pinned_memories.push(snippet);
        }
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub async fn spend_hero_point_reroll(
        &mut self,
        save_id: &str,
        stat_label: &str,
        stat_mod: i32,
        equip_bonus: i32,
        target_dc: i32,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let config = self.db.load_config()?;
        let has_key = match config.llm_provider {
            crate::models::LlmProvider::Gemini => !config.gemini_api_key.trim().is_empty(),
            crate::models::LlmProvider::OpenAiCompatible => !config.openai_base_url.trim().is_empty(),
        };
        if !has_key {
            return Err(VirgoError::AiProvider(
                "API key is missing. Open Settings to configure your AI Game Master.".to_string(),
            ));
        }

        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        if save.hero_points == 0 {
            return Err(VirgoError::RuleViolation("No Hero Points left!".to_string()));
        }
        let raw_rewind = save.prev_turn_json.clone().ok_or_else(|| {
            VirgoError::RuleViolation(
                "Cannot reroll this action (no previous turn state to rewind).".to_string(),
            )
        })?;
        let rewind: RewindData = serde_json::from_str(&raw_rewind)?;

        // Capture last action label before deleting the failed turn log entry.
        let prev_logs = self.db.list_turn_logs(&save.id, 1)?;
        let fallback_action = prev_logs
            .last()
            .map(|l| l.player_action.clone())
            .unwrap_or_else(|| "Attempt action".to_string());
        let action_label = rewind.last_action_text.clone().unwrap_or(fallback_action);

        // Rewind save state to just before the failed roll, keeping hero_points decremented.
        let new_hero_points = save.hero_points - 1;
        save.character = rewind.character;
        save.current_scene_id = rewind.current_scene_id;
        save.flags = rewind.flags;
        save.inventory = rewind.inventory;
        save.equipment = rewind.equipment;
        save.dynamic_choices = rewind.dynamic_choices;
        save.ending_reached = rewind.ending_reached;
        save.shop_open = rewind.shop_open;
        save.combat = rewind.combat;
        save.hero_points = new_hero_points;

        // Remove the old fumble turn log so the AI GM never sees the overwritten failure.
        self.db.delete_last_turn_log(&save.id)?;

        let scene = module
            .scenes
            .get(&save.current_scene_id)
            .cloned()
            .ok_or_else(|| VirgoError::NotFound("Current scene missing".to_string()))?;

        let (eff_stats, _equip_bonuses, ac) =
            compute_derived_stats(&save.character, &save.equipment, &module.items);
        let turn_num = self.db.next_turn_number(&save.id)?;
        let arc_phase = StoryArcPhase::from_progress(turn_num, module.manifest.target_turns);
        let (day_number, time_of_day) = compute_day_time(turn_num);
        let (min_dc, max_dc) = dc_bounds(save.character.level);
        let recent_logs = self.db.list_turn_logs(&save.id, 12)?;

        let dc = target_dc.clamp(min_dc, max_dc);
        let roll = roll_d20_check(stat_label, stat_mod, equip_bonus, dc, RollMode::Advantage);
        let passed = roll.success.unwrap_or(false) || roll.partial_success;
        let check_summary = format_check_summary(stat_label, &roll, dc);

        let mut notes: Vec<String> = Vec::new();
        let mut ending_requested = false;
        if let Some(cid) = rewind.last_choice_id.as_deref() {
            if let Some(dyn_c) = save.dynamic_choices.iter().find(|c| c.id == cid) {
                ending_requested = dyn_c.is_ending;
            } else if let Some(choice) = scene.choices.iter().find(|c| c.id == cid) {
                notes.extend(apply_effects(
                    &choice.effects,
                    &mut save.character,
                    &mut save.inventory,
                    &mut save.flags,
                    &module,
                ));
                let next_scene_id = if passed {
                    notes.extend(apply_effects(
                        &choice.on_success,
                        &mut save.character,
                        &mut save.inventory,
                        &mut save.flags,
                        &module,
                    ));
                    choice
                        .success_scene
                        .clone()
                        .or_else(|| choice.next_scene.clone())
                        .unwrap_or_else(|| save.current_scene_id.clone())
                } else {
                    notes.extend(apply_effects(
                        &choice.on_failure,
                        &mut save.character,
                        &mut save.inventory,
                        &mut save.flags,
                        &module,
                    ));
                    choice
                        .failure_scene
                        .clone()
                        .or_else(|| choice.next_scene.clone())
                        .unwrap_or_else(|| save.current_scene_id.clone())
                };
                let _ = self.transition_scene(&mut save, &module, &next_scene_id, &mut notes)?;
            }
        }

        let target_scene = module
            .scenes
            .get(&save.current_scene_id)
            .cloned()
            .ok_or_else(|| VirgoError::NotFound("Target scene missing".to_string()))?;

        let sys_prompt = AiGmClient::build_system_prompt(
            &module,
            &target_scene,
            &save.character,
            &eff_stats,
            ac,
            &save.equipment,
            &save.inventory,
            &save.flags,
            &save.pinned_memories,
            &save.story_summary,
            &save.reputation_tags,
            day_number,
            time_of_day,
            turn_num,
            arc_phase,
        );
        let action_prompt = format!(
            "Player spent a HERO POINT to REROLL with ADVANTAGE for: \"{}\"{}.{} \
             Outcomes already resolved by Rust: [{}]. \
             Strictly narrate this NEW rerolled outcome (do NOT treat it as the earlier failed roll!) \
             in rich Elastic Spine novel style (3–5 paragraphs, 250–450 words), \
             and generate 3–4 fresh contextual choices.",
            action_label,
            check_summary,
            if ending_requested {
                " This is a FINALE ending choice — write a deeply satisfying epilogue and populate `ending`."
            } else {
                ""
            },
            notes.join(" ")
        );

        let ai_resp = self
            .ai_client
            .run_turn(&config, &sys_prompt, &recent_logs, &action_prompt)
            .await?;

        let validated_ops = collect_validated_ai_effects(
            &ai_resp.proposed_effects,
            &module,
            save.character.gold,
            passed,
        );
        notes.extend(apply_effects(
            &validated_ops,
            &mut save.character,
            &mut save.inventory,
            &mut save.flags,
            &module,
        ));

        if !ai_resp.choices.is_empty() {
            save.dynamic_choices = ai_resp.choices;
        }
        if ai_resp.ending.is_some() {
            save.ending_reached = ai_resp.ending;
        }
        save.shop_open = ai_resp.shop_open;
        if let Some(tag) = ai_resp.reputation_tag.as_deref() {
            let t = tag.trim().to_string();
            if !t.is_empty() && !save.reputation_tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                if save.reputation_tags.len() >= 8 {
                    save.reputation_tags.remove(0);
                }
                save.reputation_tags.push(t);
            }
        }
        let mut xp_gain = 5u32;
        if let Some(entry) = ai_resp.codex_entry {
            if !save.codex.iter().any(|c| c.title.eq_ignore_ascii_case(&entry.title)) {
                save.codex.push(entry);
                xp_gain += 15;
            }
        }
        if let Some(recap) = ai_resp.story_summary_update {
            if !recap.trim().is_empty() {
                save.story_summary = recap.trim().to_string();
            }
        }
        if roll.is_nat_20 {
            xp_gain += 30;
        } else if roll.success == Some(true) {
            xp_gain += 15;
        } else if roll.partial_success {
            xp_gain += 8;
        }
        let leveled_up = award_xp(&mut save.character, xp_gain);
        if leveled_up.is_some() {
            save.hero_points = (save.hero_points + 1).min(5);
        }
        // Keep rewind snapshot available so Undo still works on the rewritten turn.
        save.prev_turn_json = Some(raw_rewind);

        self.db.save_game(&save)?;

        let full_narration = if notes.is_empty() {
            ai_resp.narration
        } else {
            format!("{}\n\n{}", ai_resp.narration, notes.join(" "))
        };
        let log = TurnLogEntry {
            id: Uuid::new_v4().to_string(),
            turn_number: turn_num,
            scene_id: save.current_scene_id.clone(),
            player_action: format!("{action_label} (Hero Point Reroll)"),
            narration: full_narration,
            npc_dialogue: ai_resp.npc_dialogue,
            dice_rolls: vec![roll.clone()],
            created_at: Utc::now().to_rfc3339(),
        };
        self.db.append_turn_log(&save.id, &log)?;
        self.record_progress(&save, &module, turn_num)?;

        self.build_snapshot(&save, &module, vec![roll])
    }

    pub fn buy_item(
        &mut self,
        save_id: &str,
        item_id: &str,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        rule_buy_item(
            &mut save.character,
            &mut save.inventory,
            item_id,
            &module.items,
            module.manifest.inventory_mode,
            module.manifest.inventory_capacity,
        )?;
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn sell_item(
        &mut self,
        save_id: &str,
        item_id: &str,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        let _ = rule_sell_item(&mut save.character, &mut save.inventory, item_id, &module.items)?;
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn undo_last_turn(&mut self, save_id: &str) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        let raw = save
            .prev_turn_json
            .clone()
            .ok_or_else(|| VirgoError::RuleViolation("No previous turn to undo".to_string()))?;
        let rewind: RewindData = serde_json::from_str(&raw)?;
        save.character = rewind.character;
        save.current_scene_id = rewind.current_scene_id;
        save.flags = rewind.flags;
        save.inventory = rewind.inventory;
        save.equipment = rewind.equipment;
        save.dynamic_choices = rewind.dynamic_choices;
        save.ending_reached = rewind.ending_reached;
        save.shop_open = rewind.shop_open;
        save.combat = rewind.combat;
        save.prev_turn_json = None;
        self.db.delete_last_turn_log(&save.id)?;
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn spend_stat_point(
        &mut self,
        save_id: &str,
        stat: StatKind,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        if save.character.unspent_stat_points == 0 {
            return Err(VirgoError::RuleViolation(
                "No unspent stat points".to_string(),
            ));
        }
        save.character.unspent_stat_points -= 1;
        save.character.base_stats.add_assign(stat, 1);
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn fork_save(
        &self,
        source_save_id: &str,
        new_slot_name: &str,
    ) -> Result<String, VirgoError> {
        self.db.duplicate_save(source_save_id, new_slot_name)
    }

    pub fn get_module_progress(&mut self, module_id: &str) -> Result<ModuleProgress, VirgoError> {
        let module = self.get_module(module_id)?;
        let mut progress = self.db.load_module_progress(module_id)?;
        self.fill_progress_totals(&mut progress, &module);
        Ok(progress)
    }

    pub fn get_module_flowchart(&mut self, module_id: &str) -> Result<FlowchartData, VirgoError> {
        let module = self.get_module(module_id)?;
        let mut progress = self.db.load_module_progress(module_id)?;
        self.fill_progress_totals(&mut progress, &module);
        let snapshot_ids: std::collections::HashSet<String> = self
            .db
            .list_branch_snapshot_ids(module_id)?
            .into_iter()
            .collect();
        let visited_set: std::collections::HashSet<&str> =
            progress.visited_scenes.iter().map(String::as_str).collect();
        let unlocked_ids: std::collections::HashSet<&str> =
            progress.unlocked_endings.iter().map(|e| e.id.as_str()).collect();

        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        for scene in module.scenes.values() {
            let mut flags_touched: Vec<String> = Vec::new();
            for op in &scene.on_enter {
                if let EffectOp::SetFlag { id, .. } = op {
                    if !flags_touched.contains(id) {
                        flags_touched.push(id.clone());
                    }
                }
            }
            for ch in &scene.choices {
                for op in ch.effects.iter().chain(ch.on_success.iter()).chain(ch.on_failure.iter()) {
                    if let EffectOp::SetFlag { id, .. } = op {
                        if !flags_touched.contains(id) {
                            flags_touched.push(id.clone());
                        }
                    }
                }
                if let Some(ns) = &ch.next_scene {
                    edges.push(FlowchartEdge {
                        from_scene: scene.id.clone(),
                        to_scene: ns.clone(),
                        choice_label: ch.label.clone(),
                        kind: "normal".to_string(),
                        condition: ch.condition.clone(),
                    });
                }
                if let Some(ss) = &ch.success_scene {
                    edges.push(FlowchartEdge {
                        from_scene: scene.id.clone(),
                        to_scene: ss.clone(),
                        choice_label: ch.label.clone(),
                        kind: "success".to_string(),
                        condition: ch.condition.clone(),
                    });
                }
                if let Some(fs) = &ch.failure_scene {
                    edges.push(FlowchartEdge {
                        from_scene: scene.id.clone(),
                        to_scene: fs.clone(),
                        choice_label: ch.label.clone(),
                        kind: "failure".to_string(),
                        condition: ch.condition.clone(),
                    });
                }
            }

            nodes.push(FlowchartNode {
                id: scene.id.clone(),
                title: scene.title.clone(),
                chapter: scene.chapter.clone(),
                is_ending: scene.is_ending,
                ending_tier: scene.ending_tier.clone(),
                ending_hint: scene.ending_hint.clone(),
                visited: visited_set.contains(scene.id.as_str()),
                unlocked: scene.is_ending && unlocked_ids.contains(scene.id.as_str()),
                has_snapshot: snapshot_ids.contains(&scene.id),
                flags_touched,
            });
        }

        Ok(FlowchartData {
            nodes,
            edges,
            progress,
        })
    }

    pub fn fork_from_branch(
        &mut self,
        module_id: &str,
        scene_id: &str,
        new_slot_name: &str,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let module = self.get_module(module_id)?;
        let (raw, turn_num) = self.db.load_branch_snapshot(module_id, scene_id)?;
        let snap: BranchSnapshotData = serde_json::from_str(&raw)?;
        let scene = module
            .scenes
            .get(&snap.current_scene_id)
            .ok_or_else(|| VirgoError::NotFound(format!("Scene '{}' missing", snap.current_scene_id)))?;
        let save_id = Uuid::new_v4().to_string();
        let stored = StoredSave {
            id: save_id.clone(),
            module_id: module_id.to_string(),
            slot_name: if new_slot_name.trim().is_empty() {
                format!("Branch: {}", scene.title)
            } else {
                new_slot_name.trim().to_string()
            },
            character: snap.character,
            current_scene_id: snap.current_scene_id.clone(),
            flags: snap.flags,
            inventory: snap.inventory,
            equipment: snap.equipment,
            combat: snap.combat,
            dynamic_choices: Vec::new(),
            ending_reached: None,
            checkpoint_json: None,
            hero_points: snap.hero_points,
            pinned_memories: snap.pinned_memories,
            story_summary: snap.story_summary,
            prev_turn_json: None,
            reputation_tags: snap.reputation_tags,
            codex: snap.codex,
            shop_open: false,
            offline_mode: false,
            updated_at: Utc::now().to_rfc3339(),
        };
        self.db.save_game(&stored)?;

        let log = TurnLogEntry {
            id: Uuid::new_v4().to_string(),
            turn_number: turn_num.max(1),
            scene_id: snap.current_scene_id,
            player_action: format!("Jump to branch: {}", scene.title),
            narration: scene.narration.clone(),
            npc_dialogue: Vec::new(),
            dice_rolls: Vec::new(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.db.append_turn_log(&save_id, &log)?;
        self.build_snapshot(&stored, &module, Vec::new())
    }

    fn fill_progress_totals(&self, progress: &mut ModuleProgress, module: &StoryModule) {
        let total_scenes = module.scenes.len() as u32;
        let total_endings = module.scenes.values().filter(|s| s.is_ending).count() as u32;
        progress.total_scenes = total_scenes;
        progress.total_endings = total_endings;
        let scene_pct = if total_scenes > 0 {
            (progress.visited_scenes.len() as f32 / total_scenes as f32).min(1.0)
        } else {
            0.0
        };
        let ending_pct = if total_endings > 0 {
            (progress.unlocked_endings.len() as f32 / total_endings as f32).min(1.0)
        } else {
            scene_pct
        };
        progress.completion_percent = ((scene_pct * 0.4 + ending_pct * 0.6) * 100.0).round() as u32;
    }

    fn record_progress(
        &self,
        save: &StoredSave,
        module: &StoryModule,
        turn_number: u32,
    ) -> Result<(), VirgoError> {
        let mut progress = self.db.load_module_progress(&save.module_id)?;
        let mut dirty = false;

        if !progress.visited_scenes.contains(&save.current_scene_id) {
            progress.visited_scenes.push(save.current_scene_id.clone());
            dirty = true;
        }
        for (fid, val) in &save.flags {
            let vstr = match val {
                FlagValue::Bool(b) => b.to_string(),
                FlagValue::Number(n) => n.to_string(),
                FlagValue::String(s) => s.clone(),
            };
            let entry = progress.seen_flags.entry(fid.clone()).or_default();
            if !entry.contains(&vstr) {
                entry.push(vstr);
                dirty = true;
            }
        }
        for c in &save.codex {
            if !progress.discovered_codex.iter().any(|x| x.title.eq_ignore_ascii_case(&c.title)) {
                progress.discovered_codex.push(c.clone());
                dirty = true;
            }
        }
        // Auto-unlock ending either from AI GM ending summary or by entering an `is_ending` scene.
        let ending_match = if let Some(end) = &save.ending_reached {
            let eid = end
                .ending_id
                .clone()
                .filter(|id| module.scenes.contains_key(id))
                .unwrap_or_else(|| save.current_scene_id.clone());
            let tier = module.scenes.get(&eid).and_then(|s| s.ending_tier.clone());
            Some((eid, end.title.clone(), end.outcome.clone(), tier, end.epilogue.clone()))
        } else if let Some(scene) = module.scenes.get(&save.current_scene_id) {
            if scene.is_ending {
                Some((
                    scene.id.clone(),
                    scene.title.clone(),
                    "victory".to_string(),
                    scene.ending_tier.clone(),
                    scene.narration.chars().take(240).collect(),
                ))
            } else {
                None
            }
        } else {
            None
        };
        if let Some((id, title, outcome, tier, epilogue)) = ending_match {
            if !progress.unlocked_endings.iter().any(|e| e.id == id) {
                progress.unlocked_endings.push(UnlockedEndingRecord {
                    id,
                    title,
                    outcome,
                    tier,
                    epilogue,
                    unlocked_at: Utc::now().to_rfc3339(),
                });
                dirty = true;
            }
        }
        if dirty {
            self.fill_progress_totals(&mut progress, module);
            self.db.save_module_progress(&progress)?;
        }

        // Save reusable branch snapshot for Jump & Fork.
        let snap = BranchSnapshotData {
            character: save.character.clone(),
            current_scene_id: save.current_scene_id.clone(),
            flags: save.flags.clone(),
            inventory: save.inventory.clone(),
            equipment: save.equipment.clone(),
            combat: save.combat.clone(),
            hero_points: save.hero_points,
            pinned_memories: save.pinned_memories.clone(),
            story_summary: save.story_summary.clone(),
            reputation_tags: save.reputation_tags.clone(),
            codex: save.codex.clone(),
        };
        if let Ok(json) = serde_json::to_string(&snap) {
            self.db
                .record_branch_snapshot(&save.module_id, &save.current_scene_id, turn_number, &json)?;
        }
        Ok(())
    }

    pub fn dismiss_ending(&mut self, save_id: &str) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        save.ending_reached = None;
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn reload_checkpoint(&mut self, save_id: &str) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        let cp_raw = save
            .checkpoint_json
            .clone()
            .ok_or_else(|| VirgoError::RuleViolation("No checkpoint saved yet".to_string()))?;
        let cp: CheckpointData = serde_json::from_str(&cp_raw)?;
        save.character = cp.character;
        save.current_scene_id = cp.current_scene_id;
        save.flags = cp.flags;
        save.inventory = cp.inventory;
        save.equipment = cp.equipment;
        save.combat = None;
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn survive_with_price(&mut self, save_id: &str) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        save.character.hp = (save.character.max_hp / 2).max(1);
        let gold_loss = save.character.gold / 5;
        save.character.gold = (save.character.gold - gold_loss).max(0);
        save.combat = None;
        self.db.save_game(&save)?;

        let turn_num = self.db.next_turn_number(&save.id)?;
        let log = TurnLogEntry {
            id: Uuid::new_v4().to_string(),
            turn_number: turn_num,
            scene_id: save.current_scene_id.clone(),
            player_action: "Survive with a Price".to_string(),
            narration: format!(
                "You cling to consciousness as darkness pulls at the edges of your vision. When your breath finally steadies, you are battered but alive (HP {}/{}{}).",
                save.character.hp,
                save.character.max_hp,
                if gold_loss > 0 { format!(", lost {gold_loss}g") } else { String::new() }
            ),
            npc_dialogue: Vec::new(),
            dice_rolls: Vec::new(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.db.append_turn_log(&save.id, &log)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn set_offline_mode(
        &mut self,
        save_id: &str,
        offline: bool,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let mut save = self.db.load_save(save_id)?;
        let module = self.get_module(&save.module_id)?;
        save.offline_mode = offline;
        self.db.save_game(&save)?;
        self.build_snapshot(&save, &module, Vec::new())
    }

    pub fn get_config(&self) -> Result<AppConfig, VirgoError> {
        self.db.load_config()
    }

    pub fn save_config(&self, config: &AppConfig) -> Result<(), VirgoError> {
        self.db.save_config(config)
    }

    fn transition_scene(
        &self,
        save: &mut StoredSave,
        module: &StoryModule,
        next_scene_id: &str,
        notes: &mut Vec<String>,
    ) -> Result<String, VirgoError> {
        let scene = module
            .scenes
            .get(next_scene_id)
            .ok_or_else(|| VirgoError::NotFound(format!("Scene '{next_scene_id}' not found")))?;
        if save.current_scene_id != next_scene_id {
            // Auto-save checkpoint before entering the new scene or combat.
            let cp = CheckpointData {
                character: save.character.clone(),
                current_scene_id: save.current_scene_id.clone(),
                flags: save.flags.clone(),
                inventory: save.inventory.clone(),
                equipment: save.equipment.clone(),
            };
            save.checkpoint_json = serde_json::to_string(&cp).ok();
            save.current_scene_id = next_scene_id.to_string();
            notes.extend(apply_effects(
                &scene.on_enter,
                &mut save.character,
                &mut save.inventory,
                &mut save.flags,
                module,
            ));
            if let Some(c) = &scene.combat {
                save.combat = Some(combat_from_def(c));
            }
        }
        Ok(scene.narration.clone())
    }

    fn build_snapshot(
        &self,
        save: &StoredSave,
        module: &StoryModule,
        last_dice_rolls: Vec<DiceRollResult>,
    ) -> Result<GameStateSnapshot, VirgoError> {
        let scene = module
            .scenes
            .get(&save.current_scene_id)
            .cloned()
            .ok_or_else(|| VirgoError::NotFound("Current scene missing".to_string()))?;
        let (effective_stats, equip_bonuses, ac) =
            compute_derived_stats(&save.character, &save.equipment, &module.items);
        let ctx = EvalContext {
            flags: &save.flags,
            stats: &effective_stats,
            inventory: &save.inventory,
            equipment: &save.equipment,
            hp: save.character.hp,
            max_hp: save.character.max_hp,
            ac,
            gold: save.character.gold,
        };
        let available_choices = resolve_choices(&scene.choices, &ctx);
        let inv_used = inventory_used(
            &save.inventory,
            &module.items,
            module.manifest.inventory_mode,
        );
        let recent_logs = self.db.list_turn_logs(&save.id, 30)?;
        let turn_number = recent_logs.last().map_or(1, |l| l.turn_number);
        let arc_phase = StoryArcPhase::from_progress(turn_number, module.manifest.target_turns);
        let (day_number, time_of_day) = compute_day_time(turn_number);
        let next_lvl_xp = next_level_xp(save.character.level);

        let mut visible_flags = Vec::new();
        let mut hidden_flag_count = 0u32;
        for (fid, fdef) in &module.flags {
            let val = save
                .flags
                .get(fid)
                .cloned()
                .unwrap_or_else(|| fdef.default.clone());
            if fdef.visible_in_journal {
                visible_flags.push(VisibleFlagState {
                    id: fid.clone(),
                    label: if fdef.journal_label.is_empty() {
                        fid.clone()
                    } else {
                        fdef.journal_label.clone()
                    },
                    flag_type: fdef.flag_type,
                    value: val,
                });
            } else {
                hidden_flag_count += 1;
            }
        }
        let _ = FlagType::Bool;

        Ok(GameStateSnapshot {
            save_id: save.id.clone(),
            slot_name: save.slot_name.clone(),
            module_id: module.manifest.id.clone(),
            module_title: module.manifest.title.clone(),
            accent_color: module.manifest.accent_color.clone(),
            mode: module.manifest.mode,
            hp_label: module.manifest.hp_label.clone(),
            currency_label: module.manifest.currency_label.clone(),
            slot_labels: module.manifest.slot_labels.clone(),
            character: save.character.clone(),
            effective_stats,
            equip_bonuses,
            ac,
            inventory: save.inventory.clone(),
            inventory_used: inv_used,
            inventory_capacity: module.manifest.inventory_capacity,
            inventory_mode: module.manifest.inventory_mode,
            equipment: save.equipment.clone(),
            flags: save.flags.clone(),
            current_scene: scene,
            available_choices,
            dynamic_choices: save.dynamic_choices.clone(),
            arc_phase,
            turn_number,
            target_turns: module.manifest.target_turns,
            ending_reached: save.ending_reached.clone(),
            has_checkpoint: save.checkpoint_json.is_some(),
            hero_points: save.hero_points,
            pinned_memories: save.pinned_memories.clone(),
            story_summary: save.story_summary.clone(),
            reputation_tags: save.reputation_tags.clone(),
            codex: save.codex.clone(),
            shop_open: save.shop_open,
            can_undo: save.prev_turn_json.is_some(),
            day_number,
            time_of_day: time_of_day.to_string(),
            next_level_xp: next_lvl_xp,
            leveled_up_to: None,
            active_combat: save.combat.clone(),
            last_dice_rolls,
            recent_logs,
            hidden_flag_count,
            visible_flags,
            offline_mode: save.offline_mode,
        })
    }
}

/// Karmic Dice (Baldur's Gate 3 style): if the player's last d20 check failed,
/// grant Advantage (2d20 keep highest) on the next check to prevent frustrating lose streaks.
fn last_roll_failed(logs: &[TurnLogEntry]) -> RollMode {
    let last_roll = logs
        .iter()
        .rev()
        .flat_map(|l| l.dice_rolls.iter().rev())
        .find(|r| r.target_dc.is_some());
    match last_roll {
        Some(r) if r.success == Some(false) && !r.partial_success => RollMode::Advantage,
        _ => RollMode::Normal,
    }
}

/// Validates AI-proposed state mutations deterministically before Rust applies them.
/// Reward effects (`add_item`, positive `add_gold`, positive `add_hp`, `set_flag`) require
/// `check_passed == true`; penalties (`add_hp < 0`, `add_gold < 0`) are always allowed.
pub fn collect_validated_ai_effects(
    proposed: &[crate::models::ProposedEffect],
    module: &StoryModule,
    current_gold: i64,
    check_passed: bool,
) -> Vec<EffectOp> {
    let mut validated_ops = Vec::new();
    for eff in proposed {
        match eff.kind.as_str() {
            "set_flag" if check_passed && module.flags.contains_key(&eff.id) => {
                let val_str = match &eff.value {
                    serde_json::Value::Bool(b) => b.to_string(),
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::String(s) => s.clone(),
                    _ => continue,
                };
                validated_ops.push(EffectOp::SetFlag {
                    id: eff.id.clone(),
                    value: val_str,
                });
            }
            "add_gold" => {
                if let Some(amt) = eff.value.as_i64() {
                    if (check_passed || amt < 0) && current_gold + amt >= 0 {
                        validated_ops.push(EffectOp::AddGold { amount: amt });
                    }
                }
            }
            "add_hp" => {
                if let Some(amt) = eff.value.as_i64() {
                    if check_passed || amt < 0 {
                        validated_ops.push(EffectOp::AddHp {
                            amount: amt.clamp(-20, 20) as i32,
                        });
                    }
                }
            }
            "add_item" if check_passed && module.items.contains_key(&eff.id) => {
                let count = eff.value.as_u64().unwrap_or(1).min(5) as u32;
                validated_ops.push(EffectOp::AddItem {
                    id: eff.id.clone(),
                    count,
                });
            }
            "remove_item" if module.items.contains_key(&eff.id) => {
                let count = eff.value.as_u64().unwrap_or(1).min(5) as u32;
                validated_ops.push(EffectOp::RemoveItem {
                    id: eff.id.clone(),
                    count,
                });
            }
            _ => {}
        }
    }
    validated_ops
}

fn format_check_summary(stat: &str, roll: &DiceRollResult, dc: i32) -> String {
    let outcome = if roll.is_nat_20 {
        "CRITICAL SUCCESS"
    } else if roll.success == Some(true) {
        "SUCCESS"
    } else if roll.partial_success {
        "PARTIAL SUCCESS (succeed at a minor cost or dramatic complication — fail forward)"
    } else if roll.is_nat_1 {
        "CRITICAL FAILURE"
    } else {
        "FAILURE"
    };
    format!(
        " [Dice Check: {stat} rolled {} vs DC {dc} ({}) -> {outcome}]",
        roll.total,
        if roll.mode == RollMode::Advantage {
            "Advantage"
        } else {
            "Normal"
        }
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RewindData {
    character: CharacterState,
    current_scene_id: String,
    flags: BTreeMap<String, FlagValue>,
    inventory: Vec<InventoryEntry>,
    equipment: BTreeMap<EquipmentSlot, String>,
    dynamic_choices: Vec<crate::models::DynamicChoice>,
    ending_reached: Option<crate::models::EndingSummary>,
    shop_open: bool,
    combat: Option<CombatState>,
    #[serde(default)]
    last_choice_id: Option<String>,
    #[serde(default)]
    last_action_text: Option<String>,
}

fn capture_rewind_json(
    save: &StoredSave,
    last_choice_id: Option<&str>,
    last_action_text: Option<&str>,
) -> Option<String> {
    let r = RewindData {
        character: save.character.clone(),
        current_scene_id: save.current_scene_id.clone(),
        flags: save.flags.clone(),
        inventory: save.inventory.clone(),
        equipment: save.equipment.clone(),
        dynamic_choices: save.dynamic_choices.clone(),
        ending_reached: save.ending_reached.clone(),
        shop_open: save.shop_open,
        combat: save.combat.clone(),
        last_choice_id: last_choice_id.map(str::to_string),
        last_action_text: last_action_text.map(str::to_string),
    };
    serde_json::to_string(&r).ok()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CheckpointData {
    character: CharacterState,
    current_scene_id: String,
    flags: BTreeMap<String, FlagValue>,
    inventory: Vec<InventoryEntry>,
    equipment: BTreeMap<EquipmentSlot, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BranchSnapshotData {
    character: CharacterState,
    current_scene_id: String,
    flags: BTreeMap<String, FlagValue>,
    inventory: Vec<InventoryEntry>,
    equipment: BTreeMap<EquipmentSlot, String>,
    combat: Option<CombatState>,
    hero_points: u32,
    pinned_memories: Vec<String>,
    story_summary: String,
    reputation_tags: Vec<String>,
    codex: Vec<crate::models::CodexEntry>,
}

fn combat_from_def(def: &crate::models::CombatEnemyDef) -> CombatState {
    CombatState {
        enemy_name: def.name.clone(),
        enemy_hp: def.max_hp,
        enemy_max_hp: def.max_hp,
        enemy_ac: def.ac,
        enemy_attack_bonus: def.attack_bonus,
        enemy_damage_dice: def.damage_dice.clone(),
        flee_dc: def.flee_dc,
        gold_reward: def.gold_reward,
        loot: def.loot.clone(),
        victory_scene: def.victory_scene.clone(),
        defeat_scene: def.defeat_scene.clone(),
        flee_scene: def.flee_scene.clone(),
        round: 1,
    }
}

fn find_manifest_root(dir: &Path) -> Option<PathBuf> {
    if dir.join("manifest.md").exists() {
        return Some(dir.to_path_buf());
    }
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if p.is_dir() && p.join("manifest.md").exists() {
            return Some(p);
        }
    }
    None
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), std::io::Error> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else {
            std::fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}
