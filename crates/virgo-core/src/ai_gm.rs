use crate::error::VirgoError;
use crate::models::{
    AiGmResponse, AppConfig, CampaignMode, CharacterState, EquipmentSlot, FlagValue,
    InventoryEntry, LlmProvider, SafetyThreshold, SceneDef, StatBlock, StoryArcPhase, StoryModule,
    TurnLogEntry,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelOption {
    pub id: String,
    pub label: String,
    pub description: String,
    pub supports_vision: bool,
    pub long_context: bool,
    pub recommended: bool,
}

fn describe_model(id: &str, display_name: &str) -> ModelOption {
    let lower = id.to_ascii_lowercase();
    if lower.contains("gemini-2.5-flash") && !lower.contains("lite") {
        ModelOption {
            id: id.to_string(),
            label: display_name.to_string(),
            description: "Best balance for RPG storytelling, long text & fast turns.".to_string(),
            supports_vision: true,
            long_context: true,
            recommended: true,
        }
    } else if lower.contains("gemini-2.5-pro") {
        ModelOption {
            id: id.to_string(),
            label: display_name.to_string(),
            description: "Deep reasoning & richest prose for long campaigns (slower).".to_string(),
            supports_vision: true,
            long_context: true,
            recommended: true,
        }
    } else if lower.contains("flash-lite") {
        ModelOption {
            id: id.to_string(),
            label: display_name.to_string(),
            description: "Ultra-fast & cheapest, good for quick short exchanges.".to_string(),
            supports_vision: true,
            long_context: true,
            recommended: false,
        }
    } else if lower.contains("gemini-2.0-flash") || lower.contains("gemini-1.5-flash") {
        ModelOption {
            id: id.to_string(),
            label: display_name.to_string(),
            description: "Reliable fast model with long context support.".to_string(),
            supports_vision: true,
            long_context: true,
            recommended: false,
        }
    } else if lower.contains("gemini-1.5-pro") {
        ModelOption {
            id: id.to_string(),
            label: display_name.to_string(),
            description: "Great for long narrative context & detailed worldbuilding.".to_string(),
            supports_vision: true,
            long_context: true,
            recommended: false,
        }
    } else {
        let vision = lower.contains("vision")
            || lower.contains("vl")
            || lower.contains("4o")
            || lower.contains("gemini")
            || lower.contains("claude-3")
            || lower.contains("claude-sonnet")
            || lower.contains("claude-opus")
            || lower.contains("pixtral");
        let long_ctx = lower.contains("gemini")
            || lower.contains("claude")
            || lower.contains("128k")
            || lower.contains("pro")
            || lower.contains("gpt-4");
        let recommended = lower.contains("claude-sonnet")
            || lower.contains("gpt-4o-mini")
            || lower.contains("deepseek-chat");
        let desc = if long_ctx {
            "Good for long narrative context and roleplay."
        } else {
            "General text model for chat & choices."
        };
        ModelOption {
            id: id.to_string(),
            label: display_name.to_string(),
            description: desc.to_string(),
            supports_vision: vision,
            long_context: long_ctx,
            recommended,
        }
    }
}

const GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta";

/// Mirrors SAPA (`MimicMessenger`) `build_safety_settings`.
pub fn build_safety_settings(threshold: SafetyThreshold) -> Vec<Value> {
    let level = threshold.gemini_value();
    [
        "HARM_CATEGORY_HARASSMENT",
        "HARM_CATEGORY_HATE_SPEECH",
        "HARM_CATEGORY_SEXUALLY_EXPLICIT",
        "HARM_CATEGORY_DANGEROUS_CONTENT",
    ]
    .into_iter()
    .map(|cat| {
        json!({
            "category": cat,
            "threshold": level
        })
    })
    .collect()
}

pub struct AiGmClient {
    http: Client,
}

impl Default for AiGmClient {
    fn default() -> Self {
        Self::new()
    }
}

impl AiGmClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(45))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    pub fn build_system_prompt(
        module: &StoryModule,
        scene: &SceneDef,
        character: &CharacterState,
        effective_stats: &StatBlock,
        ac: i32,
        equipment: &BTreeMap<EquipmentSlot, String>,
        inventory: &[InventoryEntry],
        flags: &BTreeMap<String, FlagValue>,
        pinned_memories: &[String],
        story_summary: &str,
        reputation_tags: &[String],
        day_number: u32,
        time_of_day: &str,
        turn_number: u32,
        arc_phase: StoryArcPhase,
    ) -> String {
        let valid_flags: Vec<&str> = module.flags.keys().map(String::as_str).collect();
        let valid_scenes: Vec<&str> = scene
            .choices
            .iter()
            .filter_map(|c| c.next_scene.as_deref())
            .collect();
        let item_catalog: Vec<String> = module
            .items
            .values()
            .map(|it| format!("{}|{}|{:?}|{}", it.id, it.name, it.category, it.value))
            .collect();
        let gear: Vec<String> = equipment
            .iter()
            .map(|(s, id)| format!("{}: {id}", s.as_str()))
            .collect();
        let inv: Vec<String> = inventory
            .iter()
            .map(|e| format!("{} x{}", e.item_id, e.quantity))
            .collect();
        let active_flags: Vec<String> = flags
            .iter()
            .map(|(k, v)| format!("{k}={v:?}"))
            .collect();
        let npcs_summary: Vec<String> = module
            .npcs
            .values()
            .map(|n| format!("{} ({}, {}): {}", n.name, n.role, n.initial_disposition, n.voice))
            .collect();
        let pins_block = if pinned_memories.is_empty() {
            String::new()
        } else {
            format!(
                "\nPINNED KEY MEMORIES (ALWAYS HONOR & CALLBACK):\n- {}\n",
                pinned_memories.join("\n- ")
            )
        };
        let summary_block = if story_summary.trim().is_empty() {
            String::new()
        } else {
            format!("\nPREVIOUSLY ON (Long-Term Memory):\n{story_summary}\n")
        };
        let rep_block = if reputation_tags.is_empty() {
            "None yet".to_string()
        } else {
            reputation_tags.join(", ")
        };
        let mode_guidance = match module.manifest.mode {
            CampaignMode::Combat => {
                "CAMPAIGN MODE: COMBAT RPG — Balance exploration, dialogue, tactical skill checks, gear upgrades, and combat encounters."
            }
            CampaignMode::Narrative => {
                "CAMPAIGN MODE: NON-COMBAT NARRATIVE — Do NOT force physical combat. Focus on social drama, relationships, secrets, investigation, humor, and emotional choices. Treat HP/Composure loss as embarrassment, fatigue, stress, or tension, and recovery as rest, coffee, gifts, or heartfelt moments."
            }
        };
        let (min_dc, max_dc) = crate::rules::dc_bounds(character.level);
        let needs_recap = turn_number > 1 && turn_number % 15 == 0;
        let known_endings: Vec<String> = module
            .scenes
            .values()
            .filter(|s| s.is_ending)
            .map(|s| format!("{}|{}", s.id, s.title))
            .collect();
        let endings_block = if known_endings.is_empty() {
            String::new()
        } else {
            format!("\nKnown endings (pick matching `ending_id` when finishing): [{}]", known_endings.join(", "))
        };

        let arc_guidance = match arc_phase {
            StoryArcPhase::Setup => "ARC PHASE: SETUP — Take your time. Establish atmosphere, character dynamics, quiet moments, and early mysteries naturally. Do NOT rush toward conflict resolution.",
            StoryArcPhase::RisingAction => "ARC PHASE: RISING ACTION — Deepen conflicts, reveal secrets, introduce travel, side complications, and moral dilemmas. Let the campaign breathe.",
            StoryArcPhase::Climax => "ARC PHASE: CLIMAX — Converge threads toward the central confrontation or major turning point. Build tension across multiple turns before concluding.",
            StoryArcPhase::Finale => "ARC PHASE: FINALE (Soft Ending Available) — The chronicle has reached its natural crescendo. Offer at least one meaningful ending/resolution choice (`is_ending: true`, kind: \"ending\"), while still letting the player keep exploring if they choose non-ending actions.",
        };

        format!(
            "You are the live AI Game Master for the RPG campaign '{}' ({}).\n\
             {mode_guidance}\n\
             World Lore & Tone:\n{}\n\n\
             Key NPCs & Voices:\n{}\n\n\
             Current Scene Spine: {} ({})\nGM Notes (Blueprint): {}\nScene Reference: {}\n\n\
             Time: Day {} · {} | Story Progress: Turn {} / ~{} soft target\n{}\n\n\
             Player Character: {} ({}) | Lv.{} | {} {}/{} | AC {} | {} {}\n\
             Stats: STR {} DEX {} CON {} INT {} WIS {} CHA {}\n\
             Reputation Echoes (minor NPCs react to these): [{}]\n\
             Equipped: [{}]\nInventory: [{}]\nActive Flags: [{}]\n{}{}\n\
             Allowed flag IDs: [{}]\nItem catalog (id|name|category|value): [{}]\nNext blueprint scenes: [{}]\n\n\
             ELASTIC SPINE STORYTELLING RULES:\n\
             - Full creative freedom on prose, sensory atmosphere, internal thoughts, NPC dialogue, tactical maneuvers, and organic sub-scenes.\n\
             - Stay anchored to the campaign's lore, NPC personalities, time of day, declared flags/items, and chapter direction.\n\
             - Write **DIALOGUE-FIRST** interactive drama (60–70% spoken chat, 30–40% tight stage directions): include **4 to 8 expressive `npc_dialogue` lines** per turn with natural back-and-forth banter, reactions, pauses, and character voice.\n\
             - Keep `narration` concise (short 1–2 sentence beats of action, atmosphere, and body language — NO walls of prose!).\n\
             - **INLINE DIALOGUE PLACEMENT (MANDATORY):** Insert `[[DLG:0]]`, `[[DLG:1]]`, `[[DLG:2]]`, ... directly inside `narration` at the exact spot each `npc_dialogue[i]` line is spoken (zero-indexed matching `npc_dialogue` array order) so chat bubbles appear interleaved naturally with the scene instead of dumped at the bottom!\n\
             - Handle small routine transitions inside the beats; close cleanly at a genuine turning point.\n\
             - **PROACTIVE FREE LOOT (Equipment & Consumables):** Whenever the player helps someone, investigates a room, succeeds a check, or hits a meaningful story beat, generously reward **free equipment (weapon/armor/accessory/outfit)** or **consumables/gifts** from `Item catalog` via `proposed_effects: [{{\"type\":\"add_item\",\"id\":\"<valid_item_id>\",\"value\":1}}]` (and/or `add_gold`).\n\
             - ALWAYS generate 3 to 4 contextual `choices` matching what JUST happened in your narration (mix of narrative, stat checks with `check_stat`/`check_dc`, combat/skill moves, or item use).\n\
             - CALIBRATED DC SCALE for Lv.{}: Easy `8`, Normal `10`, Hard `12-13`, Heroic `14-15` (Hard bounds: `{min_dc}-{max_dc}`). Adjust slightly harder during Climax/Finale.\n\
             - If Rust reports a `PARTIAL SUCCESS`, narrate the player succeeding at their goal with a minor cost, complication, or playful friction (fail forward—never flatly block progress).\n\
             - ALWAYS include an `emotion` field (`neutral`, `happy`, `angry`, `sad`, `surprised`, `blushing`, or `smug`) on every `npc_dialogue` line reflecting the NPC's reaction.\n\
             - Optional metadata: set `shop_open: true` when visiting a shop/cafe/market/broker; set `reputation_tag` (1 word like Merciful/Sweet/Smooth/Blunt/Tactical) when player makes a defining move; emit `codex_entry` when discovering a major location/clue/secret/faction.{}\n\
             - When the player picks an ending choice (`is_ending: true`) or the story clearly finishes, populate `ending` (with the closest `ending_id` from Known endings if applicable).{}\n\
             - Never invent undeclared flag IDs or item IDs. Rust validates and executes all dice rolls and state mutations.\n\
             - Return ONLY valid JSON matching:\n\
               {{\"narration\":\"...\",\"npc_dialogue\":[{{\"speaker\":\"...\",\"line\":\"...\",\"emotion\":\"neutral|happy|angry|sad|surprised|blushing|smug\"}}],\
                 \"choices\":[{{\"id\":\"c1\",\"label\":\"...\",\"kind\":\"narrative|check|combat|item|ending\",\"check_stat\":null or \"STR|DEX|CON|INT|WIS|CHA\",\"check_dc\":null or 10,\"is_ending\":false}}],\
                 \"ending\":null or {{\"ending_id\":\"...\",\"title\":\"...\",\"outcome\":\"victory|bittersweet|fallen\",\"epilogue\":\"...\"}},\
                 \"proposed_check\":null or {{\"stat\":\"STR|DEX|CON|INT|WIS|CHA\",\"dc\":10,\"reason\":\"...\"}},\
                 \"proposed_effects\":[{{\"type\":\"set_flag|add_gold|add_hp|add_item|remove_item\",\"id\":\"...\",\"value\":...}}],\
                 \"next_scene_id\":null or \"scene_id\",\
                 \"shop_open\":false,\
                 \"reputation_tag\":null or \"Sweet\",\
                 \"codex_entry\":null or {{\"title\":\"...\",\"category\":\"Location|Clue|Faction|NPC\",\"summary\":\"...\"}},\
                 \"story_summary_update\":null or \"3-4 sentence recap of key events so far\"}}",
            module.manifest.title,
            module.manifest.genre,
            module.world_lore.chars().take(1400).collect::<String>(),
            npcs_summary.join("\n"),
            scene.title,
            scene.id,
            scene.gm_notes,
            scene.narration,
            day_number,
            time_of_day,
            turn_number,
            module.manifest.target_turns,
            arc_guidance,
            character.name,
            character.background_name,
            character.level,
            module.manifest.hp_label,
            character.hp,
            character.max_hp,
            ac,
            character.gold,
            module.manifest.currency_label,
            effective_stats.str_stat,
            effective_stats.dex_stat,
            effective_stats.con_stat,
            effective_stats.int_stat,
            effective_stats.wis_stat,
            effective_stats.cha_stat,
            rep_block,
            gear.join(", "),
            inv.join(", "),
            active_flags.join(", "),
            pins_block,
            summary_block,
            valid_flags.join(", "),
            item_catalog.join("; "),
            valid_scenes.join(", "),
            character.level,
            if needs_recap {
                " IMPORTANT: Populate `story_summary_update` with a concise 3-4 sentence recap of key plot points, promises, secrets, and relationships so far."
            } else {
                ""
            },
            endings_block,
        )
    }

    pub async fn run_turn(
        &self,
        config: &AppConfig,
        system_prompt: &str,
        recent_logs: &[TurnLogEntry],
        player_action: &str,
    ) -> Result<AiGmResponse, VirgoError> {
        let mut history = String::new();
        for log in recent_logs.iter().rev().take(12).rev() {
            history.push_str(&format!(
                "Player: {}\nGM: {}\n",
                log.player_action, log.narration
            ));
        }
        let user_prompt = format!(
            "Recent History:\n{history}\nCurrent Player Action: {player_action}\nRespond with JSON only."
        );

        let raw_text = match config.llm_provider {
            LlmProvider::Gemini => {
                self.call_gemini(
                    &config.gemini_api_key,
                    &config.gemini_model,
                    system_prompt,
                    &user_prompt,
                    config.safety_threshold,
                )
                .await?
            }
            LlmProvider::OpenAiCompatible => {
                self.call_openai_compat(
                    &config.openai_base_url,
                    &config.openai_api_key,
                    &config.openai_model,
                    system_prompt,
                    &user_prompt,
                )
                .await?
            }
        };

        parse_ai_gm_json(&raw_text)
    }

    pub async fn list_models(&self, config: &AppConfig) -> Result<Vec<ModelOption>, VirgoError> {
        let mut models = match config.llm_provider {
            LlmProvider::Gemini => {
                if config.gemini_api_key.trim().is_empty() {
                    return Err(VirgoError::AiProvider("Enter a Gemini API key first".to_string()));
                }
                let url = format!("{GEMINI_BASE_URL}/models");
                let resp = self
                    .http
                    .get(&url)
                    .header("x-goog-api-key", config.gemini_api_key.trim())
                    .send()
                    .await?;
                let status = resp.status();
                let text = resp.text().await?;
                if !status.is_success() {
                    return Err(VirgoError::AiProvider(format!(
                        "Gemini HTTP {status}: {}",
                        extract_error_snippet(&text)
                    )));
                }
                let val: Value = serde_json::from_str(&text)?;
                let mut out = Vec::new();
                if let Some(arr) = val.get("models").and_then(Value::as_array) {
                    for m in arr {
                        let methods = m
                            .get("supportedGenerationMethods")
                            .and_then(Value::as_array);
                        let supports_gen = methods.is_some_and(|list| {
                            list.iter().any(|x| x.as_str() == Some("generateContent"))
                        });
                        if !supports_gen {
                            continue;
                        }
                        let raw_name = m.get("name").and_then(Value::as_str).unwrap_or("");
                        let id = raw_name.trim_start_matches("models/");
                        if id.is_empty() || id.contains("embedding") || id.contains("aqa") || id.contains("imagen") {
                            continue;
                        }
                        let display = m
                            .get("displayName")
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                            .unwrap_or(id);
                        out.push(describe_model(id, display));
                    }
                }
                out
            }
            LlmProvider::OpenAiCompatible => {
                if config.openai_base_url.trim().is_empty() {
                    return Err(VirgoError::AiProvider("Enter a Base URL first".to_string()));
                }
                let url = format!(
                    "{}/models",
                    config.openai_base_url.trim().trim_end_matches('/')
                );
                let mut req = self.http.get(&url);
                if !config.openai_api_key.trim().is_empty() {
                    req = req.bearer_auth(config.openai_api_key.trim());
                }
                let resp = req.send().await?;
                let status = resp.status();
                let text = resp.text().await?;
                if !status.is_success() {
                    return Err(VirgoError::AiProvider(format!(
                        "OpenAI-compatible HTTP {status}: {}",
                        extract_error_snippet(&text)
                    )));
                }
                let val: Value = serde_json::from_str(&text)?;
                let mut out = Vec::new();
                if let Some(arr) = val.get("data").and_then(Value::as_array) {
                    for m in arr.iter().take(80) {
                        let id = m.get("id").and_then(Value::as_str).unwrap_or("");
                        if id.is_empty() {
                            continue;
                        }
                        let display = m.get("name").and_then(Value::as_str).unwrap_or(id);
                        out.push(describe_model(id, display));
                    }
                }
                out
            }
        };

        models.sort_by(|a, b| {
            b.recommended
                .cmp(&a.recommended)
                .then_with(|| a.label.cmp(&b.label))
        });
        Ok(models)
    }

    pub async fn test_connection(&self, config: &AppConfig) -> Result<String, VirgoError> {
        match config.llm_provider {
            LlmProvider::Gemini => {
                let text = self
                    .call_gemini(
                        &config.gemini_api_key,
                        &config.gemini_model,
                        "Reply with JSON: {\"ok\": true}",
                        "Ping",
                        config.safety_threshold,
                    )
                    .await?;
                Ok(format!("Gemini connected ({} bytes)", text.len()))
            }
            LlmProvider::OpenAiCompatible => {
                let text = self
                    .call_openai_compat(
                        &config.openai_base_url,
                        &config.openai_api_key,
                        &config.openai_model,
                        "Reply with JSON: {\"ok\": true}",
                        "Ping",
                    )
                    .await?;
                Ok(format!("OpenAI-compatible connected ({} bytes)", text.len()))
            }
        }
    }

    async fn call_gemini(
        &self,
        api_key: &str,
        model: &str,
        system_prompt: &str,
        user_prompt: &str,
        safety: SafetyThreshold,
    ) -> Result<String, VirgoError> {
        if api_key.trim().is_empty() {
            return Err(VirgoError::AiProvider("Gemini API key is empty".to_string()));
        }
        let clean_model = model.trim().trim_start_matches("models/");
        let url = format!("{GEMINI_BASE_URL}/models/{clean_model}:generateContent");
        let body = json!({
            "system_instruction": {
                "parts": [{ "text": system_prompt }]
            },
            "contents": [{
                "role": "user",
                "parts": [{ "text": user_prompt }]
            }],
            "safetySettings": build_safety_settings(safety),
            "generationConfig": {
                "temperature": 0.88,
                "maxOutputTokens": 4096,
                "responseMimeType": "application/json"
            }
        });

        let resp = self
            .http
            .post(&url)
            .header("x-goog-api-key", api_key.trim())
            .json(&body)
            .send()
            .await?;

        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            return Err(VirgoError::AiProvider(format!(
                "Gemini HTTP {status}: {}",
                extract_error_snippet(&text)
            )));
        }

        let val: Value = serde_json::from_str(&text)?;
        val.pointer("/candidates/0/content/parts/0/text")
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| VirgoError::AiProvider("Gemini returned empty content".to_string()))
    }

    async fn call_openai_compat(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, VirgoError> {
        if base_url.trim().is_empty() {
            return Err(VirgoError::AiProvider("Base URL is empty".to_string()));
        }
        let url = format!("{}/chat/completions", base_url.trim().trim_end_matches('/'));
        let mut req = self.http.post(&url).json(&json!({
            "model": model.trim(),
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt }
            ],
            "temperature": 0.88,
            "max_tokens": 4096,
            "response_format": { "type": "json_object" }
        }));
        if !api_key.trim().is_empty() {
            req = req.bearer_auth(api_key.trim());
        }
        let resp = req.send().await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            return Err(VirgoError::AiProvider(format!(
                "OpenAI-compatible HTTP {status}: {}",
                extract_error_snippet(&text)
            )));
        }
        let val: Value = serde_json::from_str(&text)?;
        val.pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| VirgoError::AiProvider("Empty completion response".to_string()))
    }
}

fn parse_ai_gm_json(raw: &str) -> Result<AiGmResponse, VirgoError> {
    let cleaned = raw
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    serde_json::from_str::<AiGmResponse>(cleaned)
        .map_err(|e| VirgoError::AiProvider(format!("Invalid AI GM JSON: {e}")))
}

fn extract_error_snippet(raw: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(raw) {
        if let Some(msg) = v.pointer("/error/message").and_then(Value::as_str) {
            return msg.chars().take(160).collect();
        }
    }
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(160)
        .collect()
}
