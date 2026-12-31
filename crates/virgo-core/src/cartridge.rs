use crate::dice::parse_dice_expr;
use crate::error::VirgoError;
use crate::expr::validate_condition;
use crate::models::{
    BackgroundDef, CheckDef, CombatEnemyDef, EffectOp, EquipmentSlot, FlagDef, FlagType,
    FlagValue, InventoryMode, ItemCategory, ItemDef, ItemRarity, Manifest, NpcDef, SceneDef,
    StatBlock, StatKind, StoryModule, ValidationIssue,
};
use serde_yaml::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

/// Splits a Markdown file with optional YAML frontmatter (`--- ... ---`).
fn split_frontmatter(raw: &str) -> (Option<&str>, &str) {
    let trimmed = raw.trim_start_matches('\u{feff}');
    if let Some(rest) = trimmed.strip_prefix("---") {
        if let Some(end_idx) = rest.find("\n---") {
            let fm = rest[..end_idx].trim();
            let body = rest[end_idx + 4..].trim_start_matches(['\r', '\n']);
            return (Some(fm), body);
        }
    }
    (None, trimmed)
}

/// Splits Markdown content into `(id, body)` pairs using `## <id>` headings.
fn split_h2_sections(md: &str) -> Vec<(String, String)> {
    let mut sections = Vec::new();
    let mut current_id: Option<String> = None;
    let mut current_buf = String::new();

    for line in md.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            if let Some(id) = current_id.take() {
                sections.push((id, current_buf.trim().to_string()));
                current_buf.clear();
            }
            let id = rest.trim().to_string();
            if !id.is_empty() {
                current_id = Some(id);
            }
        } else if current_id.is_some() {
            current_buf.push_str(line);
            current_buf.push('\n');
        }
    }

    if let Some(id) = current_id {
        sections.push((id, current_buf.trim().to_string()));
    }
    sections
}

/// Parses bullet-list YAML keys inside a `## section` body (stripping leading `- ` on top-level keys)
/// while preserving indentation for YAML block scalars (`|` or `>`).
fn parse_section_yaml(body: &str) -> Result<Value, String> {
    let mut normalized = String::new();
    let mut in_block_scalar = false;
    for line in body.lines() {
        if in_block_scalar {
            if line.trim().is_empty() || line.starts_with(' ') || line.starts_with('\t') {
                normalized.push_str(line);
                normalized.push('\n');
                continue;
            }
            in_block_scalar = false;
        }
        let processed = if let Some(rest) = line.strip_prefix("- ") {
            rest
        } else if let Some(rest) = line.strip_prefix("  ") {
            rest
        } else {
            line
        };
        let trimmed_end = processed.trim_end();
        if trimmed_end.ends_with(": |") || trimmed_end.ends_with(": >") {
            in_block_scalar = true;
        }
        normalized.push_str(processed);
        normalized.push('\n');
    }
    serde_yaml::from_str::<Value>(&normalized).map_err(|e| e.to_string())
}

fn parse_flag_value(val: &Value) -> FlagValue {
    match val {
        Value::Bool(b) => FlagValue::Bool(*b),
        Value::Number(n) => FlagValue::Number(n.as_i64().unwrap_or(0)),
        Value::String(s) => FlagValue::String(s.clone()),
        _ => FlagValue::String(String::new()),
    }
}

fn parse_effect_list(val: Option<&Value>) -> Vec<EffectOp> {
    let Some(Value::Sequence(seq)) = val else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in seq {
        let Some(map) = entry.as_mapping() else {
            continue;
        };
        for (k, v) in map {
            let Some(op_name) = k.as_str() else {
                continue;
            };
            match op_name {
                "set_flag" => {
                    if let Some(fmap) = v.as_mapping() {
                        for (fk, fv) in fmap {
                            if let Some(fid) = fk.as_str() {
                                let vs = match fv {
                                    Value::Bool(b) => b.to_string(),
                                    Value::Number(n) => n.to_string(),
                                    Value::String(s) => s.clone(),
                                    _ => String::new(),
                                };
                                out.push(EffectOp::SetFlag {
                                    id: fid.to_string(),
                                    value: vs,
                                });
                            }
                        }
                    }
                }
                "add_item" => {
                    if let Some(imap) = v.as_mapping() {
                        for (ik, iv) in imap {
                            if let Some(iid) = ik.as_str() {
                                out.push(EffectOp::AddItem {
                                    id: iid.to_string(),
                                    count: iv.as_u64().unwrap_or(1) as u32,
                                });
                            }
                        }
                    } else if let Some(iid) = v.as_str() {
                        out.push(EffectOp::AddItem {
                            id: iid.to_string(),
                            count: 1,
                        });
                    }
                }
                "remove_item" => {
                    if let Some(imap) = v.as_mapping() {
                        for (ik, iv) in imap {
                            if let Some(iid) = ik.as_str() {
                                out.push(EffectOp::RemoveItem {
                                    id: iid.to_string(),
                                    count: iv.as_u64().unwrap_or(1) as u32,
                                });
                            }
                        }
                    } else if let Some(iid) = v.as_str() {
                        out.push(EffectOp::RemoveItem {
                            id: iid.to_string(),
                            count: 1,
                        });
                    }
                }
                "add_gold" => {
                    out.push(EffectOp::AddGold {
                        amount: v.as_i64().unwrap_or(0),
                    });
                }
                "add_hp" => {
                    out.push(EffectOp::AddHp {
                        amount: v.as_i64().unwrap_or(0) as i32,
                    });
                }
                _ => {}
            }
        }
    }
    out
}

fn get_str(map: &serde_yaml::Mapping, key: &str) -> String {
    map.get(Value::String(key.to_string()))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn get_i64(map: &serde_yaml::Mapping, key: &str, default: i64) -> i64 {
    map.get(Value::String(key.to_string()))
        .and_then(Value::as_i64)
        .unwrap_or(default)
}

fn get_bool(map: &serde_yaml::Mapping, key: &str, default: bool) -> bool {
    map.get(Value::String(key.to_string()))
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

fn parse_stats_map(val: Option<&Value>) -> StatBlock {
    let mut sb = StatBlock::default();
    if let Some(Value::Mapping(m)) = val {
        for (k, v) in m {
            if let (Some(ks), Some(num)) = (k.as_str(), v.as_i64()) {
                if let Some(kind) = StatKind::from_str_insensitive(ks) {
                    let cur = sb.get(kind);
                    sb.add_assign(kind, num as i32 - cur);
                }
            }
        }
    }
    sb
}

fn parse_manifest(raw: &str, issues: &mut Vec<ValidationIssue>) -> Option<Manifest> {
    let (Some(fm), body) = split_frontmatter(raw) else {
        issues.push(ValidationIssue {
            file: "manifest.md".to_string(),
            context: "frontmatter".to_string(),
            message: "Missing YAML frontmatter delimited by '---'".to_string(),
        });
        return None;
    };
    let val: Value = match serde_yaml::from_str(fm) {
        Ok(v) => v,
        Err(e) => {
            issues.push(ValidationIssue {
                file: "manifest.md".to_string(),
                context: "YAML".to_string(),
                message: e.to_string(),
            });
            return None;
        }
    };
    let Some(map) = val.as_mapping() else {
        return None;
    };
    let id = get_str(map, "id");
    let title = get_str(map, "title");
    let start_scene = get_str(map, "start_scene");
    if id.is_empty() || title.is_empty() || start_scene.is_empty() {
        issues.push(ValidationIssue {
            file: "manifest.md".to_string(),
            context: "required fields".to_string(),
            message: "Fields 'id', 'title', and 'start_scene' are required".to_string(),
        });
        return None;
    }

    let inv_mode = match get_str(map, "inventory_mode").to_ascii_lowercase().as_str() {
        "weight" => InventoryMode::Weight,
        _ => InventoryMode::Slots,
    };

    let mode = match get_str(map, "mode").to_ascii_lowercase().as_str() {
        "narrative" | "non_combat" | "non-combat" | "slice_of_life" => {
            crate::models::CampaignMode::Narrative
        }
        _ => crate::models::CampaignMode::Combat,
    };
    let hp_label = {
        let s = get_str(map, "hp_label");
        if s.is_empty() { "HP".to_string() } else { s }
    };
    let currency_label = {
        let s = get_str(map, "currency_label");
        if s.is_empty() { "g".to_string() } else { s }
    };
    let mut slot_labels = BTreeMap::new();
    if let Some(Value::Mapping(sm)) = map.get(Value::String("slot_labels".to_string())) {
        for (k, v) in sm {
            if let (Some(sk), Some(lv)) = (k.as_str(), v.as_str()) {
                if let Some(slot) = EquipmentSlot::from_str_insensitive(sk) {
                    slot_labels.insert(slot, lv.to_string());
                }
            }
        }
    }

    Some(Manifest {
        id,
        title,
        version: {
            let v = get_str(map, "version");
            if v.is_empty() { "1.0.0".to_string() } else { v }
        },
        author: get_str(map, "author"),
        language: {
            let l = get_str(map, "language");
            if l.is_empty() { "en".to_string() } else { l }
        },
        genre: {
            let g = get_str(map, "genre");
            if g.is_empty() { "Dark Fantasy".to_string() } else { g }
        },
        accent_color: {
            let a = get_str(map, "accent_color");
            if a.is_empty() { "#D4AF37".to_string() } else { a }
        },
        start_scene,
        mode,
        hp_label,
        currency_label,
        slot_labels,
        inventory_mode: inv_mode,
        inventory_capacity: get_i64(map, "inventory_capacity", 20).max(1) as u32,
        starting_gold: get_i64(map, "starting_gold", 0),
        target_turns: get_i64(map, "target_turns", 100).max(8) as u32,
        synopsis: body.trim().to_string(),
    })
}

fn parse_backgrounds(raw: &str, issues: &mut Vec<ValidationIssue>) -> Vec<BackgroundDef> {
    let mut out = Vec::new();
    for (id, body) in split_h2_sections(raw) {
        let val = match parse_section_yaml(&body) {
            Ok(v) => v,
            Err(e) => {
                issues.push(ValidationIssue {
                    file: "backgrounds.md".to_string(),
                    context: id,
                    message: format!("Invalid YAML: {e}"),
                });
                continue;
            }
        };
        let Some(map) = val.as_mapping() else { continue };
        let mut starting_equipment = BTreeMap::new();
        if let Some(Value::Sequence(seq)) = map.get(Value::String("starting_equipment".to_string())) {
            for entry in seq {
                if let Some(m) = entry.as_mapping() {
                    for (k, v) in m {
                        if let (Some(sk), Some(item_id)) = (k.as_str(), v.as_str()) {
                            if let Some(slot) = EquipmentSlot::from_str_insensitive(sk) {
                                starting_equipment.insert(slot, item_id.to_string());
                            } else {
                                issues.push(ValidationIssue {
                                    file: "backgrounds.md".to_string(),
                                    context: id.clone(),
                                    message: format!("Invalid equipment slot '{sk}'"),
                                });
                            }
                        }
                    }
                }
            }
        }
        let mut starting_inventory = BTreeMap::new();
        if let Some(Value::Sequence(seq)) = map.get(Value::String("starting_inventory".to_string())) {
            for entry in seq {
                if let Some(m) = entry.as_mapping() {
                    for (k, v) in m {
                        if let Some(item_id) = k.as_str() {
                            starting_inventory.insert(item_id.to_string(), v.as_u64().unwrap_or(1) as u32);
                        }
                    }
                }
            }
        }
        let mut starting_flags = BTreeMap::new();
        if let Some(Value::Sequence(seq)) = map.get(Value::String("starting_flags".to_string())) {
            for entry in seq {
                if let Some(m) = entry.as_mapping() {
                    for (k, v) in m {
                        if let Some(fid) = k.as_str() {
                            starting_flags.insert(fid.to_string(), parse_flag_value(v));
                        }
                    }
                }
            }
        }

        out.push(BackgroundDef {
            id: id.clone(),
            name: {
                let n = get_str(map, "name");
                if n.is_empty() { id } else { n }
            },
            portrait_prompt: get_str(map, "portrait_prompt"),
            stats: parse_stats_map(map.get(Value::String("stats".to_string()))),
            max_hp: get_i64(map, "max_hp", 20).max(1) as i32,
            starting_equipment,
            starting_inventory,
            starting_flags,
            bio: get_str(map, "bio").trim().to_string(),
        });
    }
    out
}

fn parse_npcs(raw: &str, issues: &mut Vec<ValidationIssue>) -> BTreeMap<String, NpcDef> {
    let mut out = BTreeMap::new();
    for (id, body) in split_h2_sections(raw) {
        let val = match parse_section_yaml(&body) {
            Ok(v) => v,
            Err(e) => {
                issues.push(ValidationIssue {
                    file: "npcs.md".to_string(),
                    context: id,
                    message: format!("Invalid YAML: {e}"),
                });
                continue;
            }
        };
        let Some(map) = val.as_mapping() else { continue };
        out.insert(
            id.clone(),
            NpcDef {
                id: id.clone(),
                name: {
                    let n = get_str(map, "name");
                    if n.is_empty() { id } else { n }
                },
                role: get_str(map, "role"),
                portrait_prompt: get_str(map, "portrait_prompt"),
                initial_disposition: {
                    let d = get_str(map, "initial_disposition");
                    if d.is_empty() { "Neutral".to_string() } else { d }
                },
                voice: get_str(map, "voice"),
                bio: get_str(map, "bio").trim().to_string(),
            },
        );
    }
    out
}

fn parse_items(raw: &str, issues: &mut Vec<ValidationIssue>) -> BTreeMap<String, ItemDef> {
    let mut out = BTreeMap::new();
    for (id, body) in split_h2_sections(raw) {
        let val = match parse_section_yaml(&body) {
            Ok(v) => v,
            Err(e) => {
                issues.push(ValidationIssue {
                    file: "items.md".to_string(),
                    context: id,
                    message: format!("Invalid YAML: {e}"),
                });
                continue;
            }
        };
        let Some(map) = val.as_mapping() else { continue };
        let category = match get_str(map, "category").to_ascii_lowercase().as_str() {
            "weapon" => ItemCategory::Weapon,
            "armor" => ItemCategory::Armor,
            "consumable" => ItemCategory::Consumable,
            "quest" => ItemCategory::Quest,
            _ => ItemCategory::Misc,
        };
        let slot_raw = get_str(map, "slot");
        let slot = if slot_raw.is_empty() {
            None
        } else {
            let parsed = EquipmentSlot::from_str_insensitive(&slot_raw);
            if parsed.is_none() {
                issues.push(ValidationIssue {
                    file: "items.md".to_string(),
                    context: id.clone(),
                    message: format!("Invalid equipment slot '{slot_raw}'"),
                });
            }
            parsed
        };
        let rarity = match get_str(map, "rarity").to_ascii_lowercase().as_str() {
            "uncommon" => ItemRarity::Uncommon,
            "rare" => ItemRarity::Rare,
            "epic" => ItemRarity::Epic,
            "legendary" => ItemRarity::Legendary,
            _ => ItemRarity::Common,
        };
        let damage_dice = {
            let d = get_str(map, "damage_dice");
            if d.is_empty() {
                None
            } else {
                if let Err(e) = parse_dice_expr(&d) {
                    issues.push(ValidationIssue {
                        file: "items.md".to_string(),
                        context: id.clone(),
                        message: format!("Invalid damage_dice: {e}"),
                    });
                }
                Some(d)
            }
        };
        let heal_dice = {
            let direct = get_str(map, "heal_hp");
            if !direct.is_empty() {
                Some(direct)
            } else if let Some(Value::Sequence(seq)) = map.get(Value::String("effects".to_string())) {
                seq.iter().find_map(|entry| {
                    entry
                        .as_mapping()
                        .and_then(|m| m.get(Value::String("heal_hp".to_string())))
                        .and_then(Value::as_str)
                        .map(ToString::to_string)
                })
            } else {
                None
            }
        };
        if let Some(h) = &heal_dice {
            if let Err(e) = parse_dice_expr(h) {
                issues.push(ValidationIssue {
                    file: "items.md".to_string(),
                    context: id.clone(),
                    message: format!("Invalid heal_hp dice: {e}"),
                });
            }
        }
        let attack_stat = {
            let s = get_str(map, "attack_stat");
            if s.is_empty() { None } else { StatKind::from_str_insensitive(&s) }
        };
        let mut bonuses = BTreeMap::new();
        if let Some(Value::Mapping(bm)) = map.get(Value::String("bonuses".to_string())) {
            for (k, v) in bm {
                if let (Some(ks), Some(num)) = (k.as_str(), v.as_i64()) {
                    if let Some(kind) = StatKind::from_str_insensitive(ks) {
                        bonuses.insert(kind, num as i32);
                    }
                }
            }
        }

        out.insert(
            id.clone(),
            ItemDef {
                id: id.clone(),
                name: {
                    let n = get_str(map, "name");
                    if n.is_empty() { id } else { n }
                },
                category,
                slot,
                rarity,
                weight: get_i64(map, "weight", 1).max(0) as u32,
                stackable: get_bool(map, "stackable", matches!(category, ItemCategory::Consumable)),
                damage_dice,
                attack_stat,
                ac_bonus: get_i64(map, "ac_bonus", 0) as i32,
                bonuses,
                value: get_i64(map, "value", 0),
                heal_dice,
                image_prompt: get_str(map, "image_prompt"),
                description: get_str(map, "description"),
            },
        );
    }
    out
}

fn parse_flags(raw: &str, issues: &mut Vec<ValidationIssue>) -> BTreeMap<String, FlagDef> {
    let mut out = BTreeMap::new();
    for (id, body) in split_h2_sections(raw) {
        let val = match parse_section_yaml(&body) {
            Ok(v) => v,
            Err(e) => {
                issues.push(ValidationIssue {
                    file: "flags.md".to_string(),
                    context: id,
                    message: format!("Invalid YAML: {e}"),
                });
                continue;
            }
        };
        let Some(map) = val.as_mapping() else { continue };
        let flag_type = match get_str(map, "type").to_ascii_lowercase().as_str() {
            "number" | "int" => FlagType::Number,
            "string" => FlagType::String,
            _ => FlagType::Bool,
        };
        let default = map
            .get(Value::String("default".to_string()))
            .map(parse_flag_value)
            .unwrap_or(match flag_type {
                FlagType::Bool => FlagValue::Bool(false),
                FlagType::Number => FlagValue::Number(0),
                FlagType::String => FlagValue::String(String::new()),
            });

        out.insert(
            id.clone(),
            FlagDef {
                id: id.clone(),
                flag_type,
                default,
                visible_in_journal: get_bool(map, "visible_in_journal", false),
                journal_label: get_str(map, "journal_label"),
            },
        );
    }
    out
}

fn parse_chapter_file(
    file_name: &str,
    raw: &str,
    issues: &mut Vec<ValidationIssue>,
) -> BTreeMap<String, SceneDef> {
    let mut scenes = BTreeMap::new();
    for (scene_id, body) in split_h2_sections(raw) {
        let mut meta_lines = Vec::new();
        let mut narration_lines = Vec::new();
        let mut choices_lines = Vec::new();
        let mut section = "meta";

        for line in body.lines() {
            let t = line.trim();
            if t.eq_ignore_ascii_case("### Narration") {
                section = "narration";
                continue;
            } else if t.eq_ignore_ascii_case("### Choices") {
                section = "choices";
                continue;
            }
            match section {
                "meta" => meta_lines.push(line),
                "narration" => narration_lines.push(line),
                "choices" => choices_lines.push(line),
                _ => {}
            }
        }

        let meta_val = if meta_lines.iter().all(|l| l.trim().is_empty()) {
            Value::Mapping(serde_yaml::Mapping::new())
        } else {
            match parse_section_yaml(&meta_lines.join("\n")) {
                Ok(v) => v,
                Err(e) => {
                    issues.push(ValidationIssue {
                        file: file_name.to_string(),
                        context: scene_id,
                        message: format!("Invalid scene metadata YAML: {e}"),
                    });
                    continue;
                }
            }
        };
        let empty_map = serde_yaml::Mapping::new();
        let map = meta_val.as_mapping().unwrap_or(&empty_map);

        let combat = map
            .get(Value::String("combat".to_string()))
            .and_then(Value::as_mapping)
            .map(|cm| {
                let mut loot = BTreeMap::new();
                if let Some(Value::Mapping(lm)) = cm.get(Value::String("loot".to_string())) {
                    for (k, v) in lm {
                        if let Some(iid) = k.as_str() {
                            loot.insert(iid.to_string(), v.as_u64().unwrap_or(1) as u32);
                        }
                    }
                }
                let damage_dice = {
                    let d = get_str(cm, "damage_dice");
                    if d.is_empty() { "1d6".to_string() } else { d }
                };
                if let Err(e) = parse_dice_expr(&damage_dice) {
                    issues.push(ValidationIssue {
                        file: file_name.to_string(),
                        context: scene_id.clone(),
                        message: format!("Invalid combat damage_dice: {e}"),
                    });
                }
                CombatEnemyDef {
                    name: get_str(cm, "name"),
                    max_hp: get_i64(cm, "max_hp", 12).max(1) as i32,
                    ac: get_i64(cm, "ac", 12) as i32,
                    attack_bonus: get_i64(cm, "attack_bonus", 2) as i32,
                    damage_dice,
                    flee_dc: get_i64(cm, "flee_dc", 12) as i32,
                    gold_reward: get_i64(cm, "gold_reward", 0),
                    loot,
                    victory_scene: get_str(cm, "victory_scene"),
                    defeat_scene: get_str(cm, "defeat_scene"),
                    flee_scene: {
                        let f = get_str(cm, "flee_scene");
                        if f.is_empty() { None } else { Some(f) }
                    },
                }
            });

        let mut choices = Vec::new();
        let choices_raw = choices_lines.join("\n");
        if !choices_raw.trim().is_empty() {
            match serde_yaml::from_str::<Value>(&choices_raw) {
                Ok(Value::Sequence(seq)) => {
                    for item in seq {
                        let Some(cm) = item.as_mapping() else { continue };
                        let cid = get_str(cm, "id");
                        let label = get_str(cm, "label");
                        if cid.is_empty() || label.is_empty() {
                            issues.push(ValidationIssue {
                                file: file_name.to_string(),
                                context: scene_id.clone(),
                                message: "Choice must include both 'id' and 'label'".to_string(),
                            });
                            continue;
                        }
                        let condition = {
                            let c = get_str(cm, "condition");
                            if c.is_empty() { None } else { Some(c) }
                        };
                        let check = cm
                            .get(Value::String("check".to_string()))
                            .and_then(Value::as_mapping)
                            .and_then(|ck| {
                                let stat = StatKind::from_str_insensitive(&get_str(ck, "stat"))?;
                                let dc = get_i64(ck, "dc", 10) as i32;
                                Some(CheckDef { stat, dc })
                            });
                        let on_success_val = cm.get(Value::String("on_success".to_string()));
                        let on_failure_val = cm.get(Value::String("on_failure".to_string()));
                        let mut success_scene = None;
                        let mut failure_scene = None;
                        if let Some(Value::Sequence(seq)) = on_success_val {
                            for e in seq {
                                if let Some(ns) = e.as_mapping().and_then(|m| m.get(Value::String("next_scene".to_string()))).and_then(Value::as_str) {
                                    success_scene = Some(ns.to_string());
                                }
                            }
                        }
                        if let Some(Value::Sequence(seq)) = on_failure_val {
                            for e in seq {
                                if let Some(ns) = e.as_mapping().and_then(|m| m.get(Value::String("next_scene".to_string()))).and_then(Value::as_str) {
                                    failure_scene = Some(ns.to_string());
                                }
                            }
                        }
                        let next_scene = {
                            let ns = get_str(cm, "next_scene");
                            if ns.is_empty() { None } else { Some(ns) }
                        };
                        choices.push(crate::models::ChoiceDef {
                            id: cid,
                            label,
                            condition,
                            check,
                            effects: parse_effect_list(cm.get(Value::String("effects".to_string()))),
                            on_success: parse_effect_list(on_success_val),
                            on_failure: parse_effect_list(on_failure_val),
                            next_scene,
                            success_scene,
                            failure_scene,
                        });
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    issues.push(ValidationIssue {
                        file: file_name.to_string(),
                        context: scene_id.clone(),
                        message: format!("Invalid choices YAML: {e}"),
                    });
                }
            }
        }

        scenes.insert(
            scene_id.clone(),
            SceneDef {
                id: scene_id.clone(),
                title: {
                    let t = get_str(map, "title");
                    if t.is_empty() { scene_id } else { t }
                },
                chapter: get_str(map, "chapter"),
                image_prompt: get_str(map, "image_prompt"),
                on_enter: parse_effect_list(map.get(Value::String("on_enter".to_string()))),
                gm_notes: get_str(map, "gm_notes").trim().to_string(),
                narration: narration_lines.join("\n").trim().to_string(),
                choices,
                combat,
                is_ending: get_bool(map, "is_ending", false),
                ending_tier: {
                    let s = get_str(map, "ending_tier");
                    if s.is_empty() { None } else { Some(s) }
                },
                ending_hint: {
                    let s = get_str(map, "ending_hint");
                    if s.is_empty() { None } else { Some(s) }
                },
            },
        );
    }
    scenes
}

/// Validates cross-file references inside a parsed `StoryModule`.
pub fn validate_module(module: &StoryModule, issues: &mut Vec<ValidationIssue>) {
    if !module.scenes.contains_key(&module.manifest.start_scene) {
        issues.push(ValidationIssue {
            file: "manifest.md".to_string(),
            context: "start_scene".to_string(),
            message: format!(
                "start_scene '{}' does not exist in any chapter file",
                module.manifest.start_scene
            ),
        });
    }

    for bg in &module.backgrounds {
        for item_id in bg.starting_equipment.values() {
            if !module.items.contains_key(item_id) {
                issues.push(ValidationIssue {
                    file: "backgrounds.md".to_string(),
                    context: bg.id.clone(),
                    message: format!("Unknown starting_equipment item '{item_id}'"),
                });
            }
        }
        for item_id in bg.starting_inventory.keys() {
            if !module.items.contains_key(item_id) {
                issues.push(ValidationIssue {
                    file: "backgrounds.md".to_string(),
                    context: bg.id.clone(),
                    message: format!("Unknown starting_inventory item '{item_id}'"),
                });
            }
        }
        for flag_id in bg.starting_flags.keys() {
            if !module.flags.contains_key(flag_id) {
                issues.push(ValidationIssue {
                    file: "backgrounds.md".to_string(),
                    context: bg.id.clone(),
                    message: format!("Unknown starting_flag '{flag_id}'"),
                });
            }
        }
    }

    for scene in module.scenes.values() {
        check_effects(&scene.on_enter, module, &scene.id, issues);
        if let Some(combat) = &scene.combat {
            for target in [&combat.victory_scene, &combat.defeat_scene] {
                if !target.is_empty() && !module.scenes.contains_key(target) {
                    issues.push(ValidationIssue {
                        file: "chapters/*.md".to_string(),
                        context: scene.id.clone(),
                        message: format!("Combat target scene '{target}' does not exist"),
                    });
                }
            }
            if let Some(flee) = &combat.flee_scene {
                if !module.scenes.contains_key(flee) {
                    issues.push(ValidationIssue {
                        file: "chapters/*.md".to_string(),
                        context: scene.id.clone(),
                        message: format!("Combat flee_scene '{flee}' does not exist"),
                    });
                }
            }
        }
        for choice in &scene.choices {
            if let Some(cond) = &choice.condition {
                match validate_condition(cond) {
                    Ok((flags, items)) => {
                        for f in flags {
                            if !module.flags.contains_key(&f) {
                                issues.push(ValidationIssue {
                                    file: "chapters/*.md".to_string(),
                                    context: format!("{} -> {}", scene.id, choice.id),
                                    message: format!("Undeclared flag '{f}' in condition"),
                                });
                            }
                        }
                        for i in items {
                            if !module.items.contains_key(&i) {
                                issues.push(ValidationIssue {
                                    file: "chapters/*.md".to_string(),
                                    context: format!("{} -> {}", scene.id, choice.id),
                                    message: format!("Undeclared item '{i}' in condition"),
                                });
                            }
                        }
                    }
                    Err(e) => {
                        issues.push(ValidationIssue {
                            file: "chapters/*.md".to_string(),
                            context: format!("{} -> {}", scene.id, choice.id),
                            message: format!("Invalid condition syntax: {e}"),
                        });
                    }
                }
            }
            check_effects(&choice.effects, module, &scene.id, issues);
            check_effects(&choice.on_success, module, &scene.id, issues);
            check_effects(&choice.on_failure, module, &scene.id, issues);

            for target in [&choice.next_scene, &choice.success_scene, &choice.failure_scene]
                .into_iter()
                .flatten()
            {
                if !module.scenes.contains_key(target) {
                    issues.push(ValidationIssue {
                        file: "chapters/*.md".to_string(),
                        context: format!("{} -> {}", scene.id, choice.id),
                        message: format!("Dangling next_scene '{target}'"),
                    });
                }
            }
        }
    }
}

fn check_effects(
    effects: &[EffectOp],
    module: &StoryModule,
    scene_id: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    for op in effects {
        match op {
            EffectOp::SetFlag { id, .. } if !module.flags.contains_key(id) => {
                issues.push(ValidationIssue {
                    file: "chapters/*.md".to_string(),
                    context: scene_id.to_string(),
                    message: format!("Undeclared flag '{id}' in effect"),
                });
            }
            EffectOp::AddItem { id, .. } | EffectOp::RemoveItem { id, .. }
                if !module.items.contains_key(id) =>
            {
                issues.push(ValidationIssue {
                    file: "chapters/*.md".to_string(),
                    context: scene_id.to_string(),
                    message: format!("Undeclared item '{id}' in effect"),
                });
            }
            _ => {}
        }
    }
}

/// Loads and validates a story module from a directory on disk.
pub fn load_module_from_dir(dir: &Path) -> Result<(StoryModule, Vec<ValidationIssue>), VirgoError> {
    let mut issues = Vec::new();

    let manifest_raw = fs::read_to_string(dir.join("manifest.md")).map_err(|_| {
        VirgoError::NotFound("Missing required manifest.md in story pack".to_string())
    })?;
    let Some(manifest) = parse_manifest(&manifest_raw, &mut issues) else {
        return Err(VirgoError::InvalidInput(
            issues
                .first()
                .map_or("Invalid manifest.md".to_string(), |i| i.message.clone()),
        ));
    };

    let world_lore = fs::read_to_string(dir.join("world.md")).unwrap_or_default();
    let backgrounds = fs::read_to_string(dir.join("backgrounds.md"))
        .map(|s| parse_backgrounds(&s, &mut issues))
        .unwrap_or_default();
    let npcs = fs::read_to_string(dir.join("npcs.md"))
        .map(|s| parse_npcs(&s, &mut issues))
        .unwrap_or_default();
    let items = fs::read_to_string(dir.join("items.md"))
        .map(|s| parse_items(&s, &mut issues))
        .unwrap_or_else(|_| {
            issues.push(ValidationIssue {
                file: "items.md".to_string(),
                context: "file".to_string(),
                message: "Missing items.md".to_string(),
            });
            BTreeMap::new()
        });
    let flags = fs::read_to_string(dir.join("flags.md"))
        .map(|s| parse_flags(&s, &mut issues))
        .unwrap_or_else(|_| {
            issues.push(ValidationIssue {
                file: "flags.md".to_string(),
                context: "file".to_string(),
                message: "Missing flags.md".to_string(),
            });
            BTreeMap::new()
        });

    let mut scenes = BTreeMap::new();
    let chapters_dir = dir.join("chapters");
    if chapters_dir.is_dir() {
        let mut entries: Vec<_> = fs::read_dir(&chapters_dir)?
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == "md"))
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let fname = entry.file_name().to_string_lossy().to_string();
            let raw = fs::read_to_string(entry.path())?;
            scenes.extend(parse_chapter_file(&format!("chapters/{fname}"), &raw, &mut issues));
        }
    } else {
        issues.push(ValidationIssue {
            file: "chapters/".to_string(),
            context: "directory".to_string(),
            message: "Missing chapters/ directory with at least one .md file".to_string(),
        });
    }

    let module = StoryModule {
        manifest,
        world_lore,
        backgrounds,
        npcs,
        items,
        flags,
        scenes,
    };
    validate_module(&module, &mut issues);
    Ok((module, issues))
}

/// Extracts a `.zip` story pack from raw in-memory bytes safely (preventing Zip Slip).
/// Used on Android where file pickers return `content://` URIs rather than filesystem paths.
pub fn extract_zip_bytes(bytes: &[u8], dest_dir: &Path) -> Result<(), VirgoError> {
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor)?;
    fs::create_dir_all(dest_dir)?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(safe_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dest_dir.join(safe_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            fs::write(&out_path, buf)?;
        }
    }
    Ok(())
}

/// Extracts a `.zip` story pack into `dest_dir` safely (preventing Zip Slip path traversal).
pub fn extract_zip_module(zip_path: &Path, dest_dir: &Path) -> Result<(), VirgoError> {
    let file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    fs::create_dir_all(dest_dir)?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(safe_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dest_dir.join(safe_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            fs::write(&out_path, buf)?;
        }
    }
    Ok(())
}

/// Formats validation issues into a ready-to-paste fix prompt for Gemini App.
pub fn format_gemini_fix_prompt(issues: &[ValidationIssue]) -> String {
    let mut out = String::from(
        "My Virgo RPG story pack failed validation. Please fix the following issues and output only the corrected Markdown sections:\n\n",
    );
    for (idx, issue) in issues.iter().enumerate() {
        out.push_str(&format!(
            "{}. [{} | {}] {}\n",
            idx + 1,
            issue.file,
            issue.context,
            issue.message
        ));
    }
    out
}
