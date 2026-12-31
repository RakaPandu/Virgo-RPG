use crate::dice::{parse_dice_expr, roll_d20_check, roll_dice_expr, DiceRollResult, RollMode};
use crate::error::VirgoError;
use crate::expr::{eval_condition, EvalContext};
use crate::models::{
    CharacterState, ChoiceDef, CombatState, EffectOp, EquipmentSlot, FlagType, FlagValue,
    InventoryEntry, InventoryMode, ItemCategory, ItemDef, ResolvedChoice, StatBlock, StatKind,
    StoryModule,
};
use std::collections::BTreeMap;

/// Computes effective stats (base + equipped bonuses), per-stat equipment bonuses, and AC.
pub fn compute_derived_stats(
    character: &CharacterState,
    equipment: &BTreeMap<EquipmentSlot, String>,
    items: &BTreeMap<String, ItemDef>,
) -> (StatBlock, BTreeMap<StatKind, i32>, i32) {
    let mut effective = character.base_stats.clone();
    let mut bonuses: BTreeMap<StatKind, i32> = BTreeMap::new();
    let mut armor_ac_bonus = 0i32;

    for item_id in equipment.values() {
        if let Some(def) = items.get(item_id) {
            armor_ac_bonus += def.ac_bonus;
            for (stat, delta) in &def.bonuses {
                effective.add_assign(*stat, *delta);
                *bonuses.entry(*stat).or_insert(0) += *delta;
            }
        }
    }

    let ac = 10 + effective.get_mod(StatKind::Dex) + armor_ac_bonus;
    (effective, bonuses, ac)
}

pub fn inventory_used(
    inventory: &[InventoryEntry],
    items: &BTreeMap<String, ItemDef>,
    mode: InventoryMode,
) -> u32 {
    match mode {
        InventoryMode::Slots => inventory.len() as u32,
        InventoryMode::Weight => inventory
            .iter()
            .map(|e| {
                let w = items.get(&e.item_id).map_or(1, |d| d.weight);
                w.saturating_mul(e.quantity)
            })
            .sum(),
    }
}

pub fn add_item_to_inventory(
    inventory: &mut Vec<InventoryEntry>,
    item_id: &str,
    qty: u32,
    items: &BTreeMap<String, ItemDef>,
) {
    if qty == 0 {
        return;
    }
    let stackable = items.get(item_id).is_some_and(|d| d.stackable);
    if stackable {
        if let Some(existing) = inventory.iter_mut().find(|e| e.item_id == item_id) {
            existing.quantity = existing.quantity.saturating_add(qty);
            return;
        }
    }
    if stackable {
        inventory.push(InventoryEntry {
            item_id: item_id.to_string(),
            quantity: qty,
        });
    } else {
        for _ in 0..qty {
            inventory.push(InventoryEntry {
                item_id: item_id.to_string(),
                quantity: 1,
            });
        }
    }
}

pub fn remove_item_from_inventory(
    inventory: &mut Vec<InventoryEntry>,
    item_id: &str,
    qty: u32,
) -> bool {
    let available: u32 = inventory
        .iter()
        .filter(|e| e.item_id == item_id)
        .map(|e| e.quantity)
        .sum();
    if available < qty {
        return false;
    }
    let mut remaining = qty;
    inventory.retain_mut(|e| {
        if e.item_id != item_id || remaining == 0 {
            return true;
        }
        if e.quantity <= remaining {
            remaining -= e.quantity;
            false
        } else {
            e.quantity -= remaining;
            remaining = 0;
            true
        }
    });
    true
}

pub fn equip_item(
    inventory: &mut Vec<InventoryEntry>,
    equipment: &mut BTreeMap<EquipmentSlot, String>,
    item_id: &str,
    items: &BTreeMap<String, ItemDef>,
) -> Result<EquipmentSlot, VirgoError> {
    let def = items
        .get(item_id)
        .ok_or_else(|| VirgoError::NotFound(format!("Item '{item_id}' not found")))?;
    let slot = def
        .slot
        .ok_or_else(|| VirgoError::RuleViolation(format!("'{}' cannot be equipped", def.name)))?;

    if !remove_item_from_inventory(inventory, item_id, 1) {
        return Err(VirgoError::RuleViolation(format!(
            "'{}' is not in inventory",
            def.name
        )));
    }

    if let Some(previous_id) = equipment.insert(slot, item_id.to_string()) {
        add_item_to_inventory(inventory, &previous_id, 1, items);
    }
    Ok(slot)
}

pub fn unequip_slot(
    inventory: &mut Vec<InventoryEntry>,
    equipment: &mut BTreeMap<EquipmentSlot, String>,
    slot: EquipmentSlot,
    items: &BTreeMap<String, ItemDef>,
    mode: InventoryMode,
    capacity: u32,
) -> Result<String, VirgoError> {
    let Some(item_id) = equipment.get(&slot).cloned() else {
        return Err(VirgoError::RuleViolation(format!(
            "Slot '{}' is already empty",
            slot.as_str()
        )));
    };
    let item_cost = match mode {
        InventoryMode::Slots => {
            let stackable = items.get(&item_id).is_some_and(|d| d.stackable);
            if stackable && inventory.iter().any(|e| e.item_id == item_id) {
                0
            } else {
                1
            }
        }
        InventoryMode::Weight => items.get(&item_id).map_or(1, |d| d.weight),
    };
    if inventory_used(inventory, items, mode) + item_cost > capacity {
        return Err(VirgoError::RuleViolation(
            "Inventory is full — free up space before unequipping".to_string(),
        ));
    }
    equipment.remove(&slot);
    add_item_to_inventory(inventory, &item_id, 1, items);
    Ok(item_id)
}

pub fn use_consumable(
    character: &mut CharacterState,
    inventory: &mut Vec<InventoryEntry>,
    item_id: &str,
    items: &BTreeMap<String, ItemDef>,
) -> Result<(String, Option<DiceRollResult>), VirgoError> {
    let def = items
        .get(item_id)
        .ok_or_else(|| VirgoError::NotFound(format!("Item '{item_id}' not found")))?;
    if !remove_item_from_inventory(inventory, item_id, 1) {
        return Err(VirgoError::RuleViolation(format!(
            "'{}' is not in inventory",
            def.name
        )));
    }

    if let Some(heal_str) = &def.heal_dice {
        let expr = parse_dice_expr(heal_str).map_err(VirgoError::InvalidInput)?;
        let roll = roll_dice_expr(&expr, &format!("Heal ({})", def.name));
        let healed = roll.total.max(0);
        character.hp = (character.hp + healed).min(character.max_hp);
        Ok((
            format!("You used {} and restored {} HP.", def.name, healed),
            Some(roll),
        ))
    } else {
        Ok((format!("You used {}.", def.name), None))
    }
}

pub fn apply_effects(
    effects: &[EffectOp],
    character: &mut CharacterState,
    inventory: &mut Vec<InventoryEntry>,
    flags: &mut BTreeMap<String, FlagValue>,
    module: &StoryModule,
) -> Vec<String> {
    let mut notes = Vec::new();
    for op in effects {
        match op {
            EffectOp::SetFlag { id, value } => {
                let Some(flag_def) = module.flags.get(id) else {
                    continue;
                };
                match flag_def.flag_type {
                    FlagType::Bool => {
                        let b = matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes");
                        flags.insert(id.clone(), FlagValue::Bool(b));
                    }
                    FlagType::Number => {
                        let trimmed = value.trim();
                        let current = flags
                            .get(id)
                            .and_then(FlagValue::as_number)
                            .unwrap_or(0);
                        let next = if let Some(delta_s) = trimmed.strip_prefix('+') {
                            current + delta_s.parse::<i64>().unwrap_or(0)
                        } else if let Some(delta_s) = trimmed.strip_prefix('-') {
                            current - delta_s.parse::<i64>().unwrap_or(0)
                        } else {
                            trimmed.parse::<i64>().unwrap_or(current)
                        };
                        flags.insert(id.clone(), FlagValue::Number(next));
                    }
                    FlagType::String => {
                        flags.insert(id.clone(), FlagValue::String(value.clone()));
                    }
                }
            }
            EffectOp::AddItem { id, count } => {
                if module.items.contains_key(id) {
                    add_item_to_inventory(inventory, id, *count, &module.items);
                    let name = &module.items[id].name;
                    notes.push(format!("Received {name} ×{count}."));
                }
            }
            EffectOp::RemoveItem { id, count } => {
                if remove_item_from_inventory(inventory, id, *count) {
                    if let Some(item) = module.items.get(id) {
                        notes.push(format!("Lost {} ×{count}.", item.name));
                    }
                }
            }
            EffectOp::AddGold { amount } => {
                character.gold = (character.gold + amount).max(0);
                if *amount > 0 {
                    notes.push(format!("Gained {amount}g."));
                } else if *amount < 0 {
                    notes.push(format!("Spent {}g.", -amount));
                }
            }
            EffectOp::AddHp { amount } => {
                character.hp = (character.hp + amount).clamp(0, character.max_hp);
                if *amount > 0 {
                    notes.push(format!("Recovered {amount} HP."));
                } else if *amount < 0 {
                    notes.push(format!("Took {} damage.", -amount));
                }
            }
        }
    }
    notes
}

pub fn resolve_choices(choices: &[ChoiceDef], ctx: &EvalContext<'_>) -> Vec<ResolvedChoice> {
    choices
        .iter()
        .map(|c| {
            let enabled = match &c.condition {
                Some(cond) => eval_condition(cond, ctx).unwrap_or(false),
                None => true,
            };
            ResolvedChoice {
                id: c.id.clone(),
                label: c.label.clone(),
                enabled,
                check_stat: c.check.as_ref().map(|k| k.stat),
                check_dc: c.check.as_ref().map(|k| k.dc),
                has_condition: c.condition.is_some(),
            }
        })
        .collect()
}

pub enum CombatOutcome {
    Ongoing(String),
    Victory(String),
    Defeat(String),
    Fled(String),
}

pub fn resolve_player_attack(
    character: &mut CharacterState,
    effective_stats: &StatBlock,
    equip_bonuses: &BTreeMap<StatKind, i32>,
    ac: i32,
    equipment: &BTreeMap<EquipmentSlot, String>,
    items: &BTreeMap<String, ItemDef>,
    combat: &mut CombatState,
) -> (CombatOutcome, Vec<DiceRollResult>) {
    let mut rolls = Vec::new();
    let weapon = equipment.get(&EquipmentSlot::MainHand).and_then(|id| items.get(id));
    let attack_stat = weapon.and_then(|w| w.attack_stat).unwrap_or(StatKind::Str);
    let dmg_str = weapon
        .and_then(|w| w.damage_dice.as_deref())
        .unwrap_or("1d4");
    let weapon_name = weapon.map_or("Unarmed Strike", |w| w.name.as_str());
    let stat_mod = effective_stats.get_mod(attack_stat);
    let eq_bonus = equip_bonuses.get(&attack_stat).copied().unwrap_or(0);

    let atk_roll = roll_d20_check(
        &format!("Attack ({weapon_name})"),
        stat_mod,
        eq_bonus,
        combat.enemy_ac,
        RollMode::Normal,
    );
    let hit = atk_roll.success.unwrap_or(false);
    let crit = atk_roll.is_nat_20;
    rolls.push(atk_roll);

    let mut summary = String::new();
    if hit {
        let mut expr = parse_dice_expr(dmg_str).unwrap_or(crate::dice::DiceExpr {
            count: 1,
            sides: 4,
            modifier: 0,
        });
        if crit {
            expr.count = expr.count.saturating_mul(2).max(1);
        }
        let mut dmg_roll = roll_dice_expr(&expr, &format!("Damage ({weapon_name})"));
        let dmg_total = (dmg_roll.total + stat_mod.max(0)).max(1);
        dmg_roll.stat_modifier = stat_mod.max(0);
        dmg_roll.total = dmg_total;
        combat.enemy_hp = (combat.enemy_hp - dmg_total).max(0);
        rolls.push(dmg_roll);
        summary.push_str(&format!(
            "{}Hit {} for {} damage! ",
            if crit { "CRITICAL! " } else { "" },
            combat.enemy_name,
            dmg_total
        ));
    } else {
        summary.push_str(&format!("Your {weapon_name} glances off {}. ", combat.enemy_name));
    }

    if combat.enemy_hp <= 0 {
        summary.push_str(&format!("{} is defeated!", combat.enemy_name));
        return (CombatOutcome::Victory(summary), rolls);
    }

    // Enemy counter-attack
    let enemy_roll = roll_d20_check(
        &format!("{} Attack", combat.enemy_name),
        combat.enemy_attack_bonus,
        0,
        ac,
        RollMode::Normal,
    );
    let enemy_hit = enemy_roll.success.unwrap_or(false);
    rolls.push(enemy_roll);

    if enemy_hit {
        let expr = parse_dice_expr(&combat.enemy_damage_dice).unwrap_or(crate::dice::DiceExpr {
            count: 1,
            sides: 6,
            modifier: 0,
        });
        let dmg_roll = roll_dice_expr(&expr, &format!("{} Damage", combat.enemy_name));
        let dmg = dmg_roll.total.max(1);
        character.hp = (character.hp - dmg).max(0);
        rolls.push(dmg_roll);
        summary.push_str(&format!("{} strikes back for {} damage.", combat.enemy_name, dmg));
    } else {
        summary.push_str(&format!("{} swings wide and misses.", combat.enemy_name));
    }

    combat.round += 1;
    if character.hp <= 0 {
        (CombatOutcome::Defeat(summary), rolls)
    } else {
        (CombatOutcome::Ongoing(summary), rolls)
    }
}

pub fn resolve_combat_flee(
    character: &mut CharacterState,
    effective_stats: &StatBlock,
    ac: i32,
    combat: &mut CombatState,
) -> (CombatOutcome, Vec<DiceRollResult>) {
    let mut rolls = Vec::new();
    let flee_roll = roll_d20_check(
        "Flee [DEX]",
        effective_stats.get_mod(StatKind::Dex),
        0,
        combat.flee_dc,
        RollMode::Normal,
    );
    let escaped = flee_roll.success.unwrap_or(false);
    rolls.push(flee_roll);

    if escaped {
        return (
            CombatOutcome::Fled(format!("You break away from {} and escape!", combat.enemy_name)),
            rolls,
        );
    }

    let enemy_roll = roll_d20_check(
        &format!("{} Opportunity Attack", combat.enemy_name),
        combat.enemy_attack_bonus,
        0,
        ac,
        RollMode::Normal,
    );
    let hit = enemy_roll.success.unwrap_or(false);
    rolls.push(enemy_roll);

    let mut summary = "Failed to escape! ".to_string();
    if hit {
        let expr = parse_dice_expr(&combat.enemy_damage_dice).unwrap_or(crate::dice::DiceExpr {
            count: 1,
            sides: 6,
            modifier: 0,
        });
        let dmg_roll = roll_dice_expr(&expr, &format!("{} Damage", combat.enemy_name));
        let dmg = dmg_roll.total.max(1);
        character.hp = (character.hp - dmg).max(0);
        rolls.push(dmg_roll);
        summary.push_str(&format!("{} clips you for {} damage.", combat.enemy_name, dmg));
    } else {
        summary.push_str(&format!("You barely dodge {}'s lunge.", combat.enemy_name));
    }

    combat.round += 1;
    if character.hp <= 0 {
        (CombatOutcome::Defeat(summary), rolls)
    } else {
        (CombatOutcome::Ongoing(summary), rolls)
    }
}

/// Calibrated proficiency bonus that scales smoothly with player level (avoids trivializing late-game checks).
pub fn proficiency_bonus(level: u32) -> i32 {
    if level <= 2 {
        1
    } else if level <= 5 {
        2
    } else {
        3
    }
}

/// Calibrated DC clamp bounds scaled to player level so early game is fair and late game stays tense.
pub fn dc_bounds(level: u32) -> (i32, i32) {
    let max_dc = (13 + (level / 2) as i32).min(17);
    (7, max_dc)
}

/// Derives Day N & Time-of-Day automatically from turn_number (3 turns per phase, 12 turns per day).
pub fn compute_day_time(turn_number: u32) -> (u32, &'static str) {
    let zero_based = turn_number.saturating_sub(1);
    let day = (zero_based / 12) + 1;
    let phase = match (zero_based % 12) / 3 {
        0 => "Morning",
        1 => "Afternoon",
        2 => "Evening",
        _ => "Night",
    };
    (day, phase)
}

pub fn next_level_xp(level: u32) -> u32 {
    level.max(1) * 100
}

/// Awards XP, handling multi-level-ups cleanly (+4 max_hp, +4 heal, +1 unspent_stat_points per level).
pub fn award_xp(character: &mut CharacterState, amount: u32) -> Option<u32> {
    character.xp = character.xp.saturating_add(amount);
    let mut leveled = None;
    while character.xp >= next_level_xp(character.level) {
        let cost = next_level_xp(character.level);
        character.xp -= cost;
        character.level = character.level.saturating_add(1);
        character.max_hp = character.max_hp.saturating_add(4);
        character.hp = (character.hp + 4).min(character.max_hp);
        character.unspent_stat_points = character.unspent_stat_points.saturating_add(1);
        leveled = Some(character.level);
    }
    leveled
}

/// Purchases an item from the module catalog using currency, enforcing gold & inventory capacity.
pub fn buy_item(
    character: &mut CharacterState,
    inventory: &mut Vec<InventoryEntry>,
    item_id: &str,
    items: &BTreeMap<String, ItemDef>,
    mode: InventoryMode,
    capacity: u32,
) -> Result<String, VirgoError> {
    let def = items
        .get(item_id)
        .ok_or_else(|| VirgoError::NotFound(format!("Item '{item_id}' not found")))?;
    if def.value <= 0 {
        return Err(VirgoError::RuleViolation(format!(
            "'{}' is not for sale",
            def.name
        )));
    }
    if character.gold < def.value {
        return Err(VirgoError::RuleViolation(format!(
            "Not enough currency for '{}' (need {})",
            def.name, def.value
        )));
    }
    let cost = match mode {
        InventoryMode::Slots => {
            if def.stackable && inventory.iter().any(|e| e.item_id == item_id) {
                0
            } else {
                1
            }
        }
        InventoryMode::Weight => def.weight,
    };
    if inventory_used(inventory, items, mode) + cost > capacity {
        return Err(VirgoError::RuleViolation(
            "Inventory is full — make room before buying".to_string(),
        ));
    }
    character.gold -= def.value;
    add_item_to_inventory(inventory, item_id, 1, items);
    Ok(def.name.clone())
}

/// Sells 1 unit of an item back for 50% of its value (quest items cannot be sold).
pub fn sell_item(
    character: &mut CharacterState,
    inventory: &mut Vec<InventoryEntry>,
    item_id: &str,
    items: &BTreeMap<String, ItemDef>,
) -> Result<(String, i64), VirgoError> {
    let def = items
        .get(item_id)
        .ok_or_else(|| VirgoError::NotFound(format!("Item '{item_id}' not found")))?;
    if def.category == ItemCategory::Quest {
        return Err(VirgoError::RuleViolation(
            "Quest / Key items cannot be sold".to_string(),
        ));
    }
    if !remove_item_from_inventory(inventory, item_id, 1) {
        return Err(VirgoError::RuleViolation(format!(
            "'{}' is not in inventory",
            def.name
        )));
    }
    let resale = (def.value / 2).max(1);
    character.gold += resale;
    Ok((def.name.clone(), resale))
}
