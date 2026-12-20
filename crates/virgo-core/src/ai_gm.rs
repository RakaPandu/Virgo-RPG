use crate::error::VirgoError;
use crate::models::{
    AiGmResponse, AppConfig, CharacterState, EquipmentSlot, FlagValue, InventoryEntry,
    LlmProvider, SafetyThreshold, SceneDef, StatBlock, StoryModule, TurnLogEntry,
};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Duration;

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
    ) -> String {
        let valid_flags: Vec<&str> = module.flags.keys().map(String::as_str).collect();
        let valid_scenes: Vec<&str> = scene
            .choices
            .iter()
            .filter_map(|c| c.next_scene.as_deref())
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

        format!(
            "You are the AI Game Master for the RPG module '{}' ({}).\n\
             Tone & World Lore:\n{}\n\n\
             Current Scene: {} ({})\nGM Notes: {}\nBase Narration: {}\n\n\
             Player Character: {} ({}) | HP {}/{} | AC {} | Gold {}g\n\
             Stats: STR {} DEX {} CON {} INT {} WIS {} CHA {}\n\
             Equipped: [{}]\nInventory: [{}]\nFlags: [{}]\n\n\
             Allowed flag IDs: [{}]\nSuggested next scenes: [{}]\n\n\
             STRICT RULES:\n\
             - Return ONLY valid JSON matching:\n\
               {{\"narration\":\"...\",\"npc_dialogue\":[{{\"speaker\":\"...\",\"line\":\"...\"}}],\
                 \"proposed_check\":null or {{\"stat\":\"STR|DEX|CON|INT|WIS|CHA\",\"dc\":12,\"reason\":\"...\"}},\
                 \"proposed_effects\":[{{\"type\":\"set_flag|add_gold|add_hp|add_item|remove_item\",\"id\":\"...\",\"value\":...}}],\
                 \"next_scene_id\":null or \"scene_id\"}}\n\
             - Never invent undeclared flag IDs or item IDs. Rust validates and executes all rolls and mutations.",
            module.manifest.title,
            module.manifest.genre,
            module.world_lore.chars().take(1200).collect::<String>(),
            scene.title,
            scene.id,
            scene.gm_notes,
            scene.narration,
            character.name,
            character.background_name,
            character.hp,
            character.max_hp,
            ac,
            character.gold,
            effective_stats.str_stat,
            effective_stats.dex_stat,
            effective_stats.con_stat,
            effective_stats.int_stat,
            effective_stats.wis_stat,
            effective_stats.cha_stat,
            gear.join(", "),
            inv.join(", "),
            active_flags.join(", "),
            valid_flags.join(", "),
            valid_scenes.join(", "),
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
        for log in recent_logs.iter().rev().take(6).rev() {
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
                "temperature": 0.85,
                "maxOutputTokens": 1200,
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
            "temperature": 0.85,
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
