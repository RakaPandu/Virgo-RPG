use std::path::Path;
use virgo_core::cartridge::load_module_from_dir;
use virgo_core::models::{EquipmentSlot, FlagValue};
use virgo_core::VirgoEngine;

#[test]
fn starter_campaign_validates_with_zero_issues() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("starter-campaigns")
        .join("ashfall-citadel");
    let (module, issues) = load_module_from_dir(&dir).expect("starter module should load");
    assert_eq!(module.manifest.id, "ashfall-citadel");
    assert!(issues.is_empty(), "Unexpected validation issues: {issues:#?}");
    assert_eq!(module.backgrounds.len(), 2);
    assert!(module.items.contains_key("rusted_longsword"));
    assert!(module.scenes.contains_key("ch01_gate"));
}

#[test]
fn full_playthrough_slice_updates_flags_gold_and_equipment() {
    let tmp = std::env::temp_dir().join(format!("virgo_test_{}", uuid::Uuid::new_v4().simple()));
    let mut engine = VirgoEngine::new(&tmp).expect("engine init");

    let starter = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("starter-campaigns")
        .join("ashfall-citadel");
    let import = engine.import_dir(&starter).expect("import starter");
    assert!(import.issues.is_empty(), "Issues: {:?}", import.issues);

    let snap = engine
        .start_new_game(&import.module_id, "bg_exiled_knight", "Kaelen", "Slot 1")
        .expect("start game");
    assert_eq!(snap.character.name, "Kaelen");
    assert_eq!(snap.character.gold, 25);
    assert_eq!(snap.effective_stats.str_stat, 16); // 15 base + 1 rusted_longsword
    assert_eq!(snap.ac, 14); // 10 + 0 DEX + 4 chainmail_hauberk

    // Unequip weapon and verify effective stat drops back to base 15
    let after_unequip = engine
        .unequip(&snap.save_id, EquipmentSlot::MainHand)
        .expect("unequip");
    assert_eq!(after_unequip.effective_stats.str_stat, 15);

    // Re-equip weapon
    let after_equip = engine
        .equip(&snap.save_id, "rusted_longsword")
        .expect("equip");
    assert_eq!(after_equip.effective_stats.str_stat, 16);

    // Choose bribe_guard (costs 10g, sets gate_bribed = true, faction_iron_trust = +1)
    let after_bribe = engine
        .choose_option_deterministic(&snap.save_id, "bribe_guard")
        .expect("choose bribe");
    assert_eq!(after_bribe.character.gold, 15);
    assert_eq!(after_bribe.current_scene.id, "ch01_courtyard");
    assert_eq!(
        after_bribe.flags.get("gate_bribed"),
        Some(&FlagValue::Bool(true))
    );
    assert_eq!(
        after_bribe.flags.get("faction_iron_trust"),
        Some(&FlagValue::Number(1))
    );

    let _ = std::fs::remove_dir_all(&tmp);
}
