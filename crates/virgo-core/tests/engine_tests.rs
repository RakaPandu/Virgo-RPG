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
fn kunci_induk_campaign_validates_with_zero_issues() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("starter-campaigns")
        .join("kunci-induk");
    let (module, issues) = load_module_from_dir(&dir).expect("kunci-induk module should load");
    assert_eq!(module.manifest.id, "kunci-induk");
    assert!(issues.is_empty(), "Unexpected validation issues: {issues:#?}");
    assert_eq!(module.backgrounds.len(), 3);
    assert!(module.items.contains_key("kunci_induk"));
    assert!(module.scenes.contains_key("ch01_gerbang"));
    assert!(module.scenes.contains_key("end_getir"));
    // Portrait assets exist for the three main female NPCs (7-expression sets).
    for npc in ["rani", "salsa", "niken"] {
        for expr in ["neutral", "happy", "angry", "sad", "surprised", "blushing", "smug"] {
            let path = dir
                .join("assets")
                .join("npcs")
                .join(format!("{npc}_{expr}.jpg"));
            assert!(path.exists(), "missing portrait {}", path.display());
        }
    }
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

#[test]
fn economy_xp_day_time_and_balance_curve_work() {
    use virgo_core::models::StatKind;
    use virgo_core::rules::{award_xp, compute_day_time, dc_bounds, proficiency_bonus};

    assert_eq!(compute_day_time(1), (1, "Morning"));
    assert_eq!(compute_day_time(4), (1, "Afternoon"));
    assert_eq!(compute_day_time(10), (1, "Night"));
    assert_eq!(compute_day_time(13), (2, "Morning"));

    assert_eq!(proficiency_bonus(1), 1);
    assert_eq!(proficiency_bonus(4), 2);
    assert_eq!(proficiency_bonus(6), 3);
    assert_eq!(dc_bounds(1), (7, 13));
    assert_eq!(dc_bounds(4), (7, 15));
    assert_eq!(dc_bounds(8), (7, 17));

    let tmp = std::env::temp_dir().join(format!("virgo_econ_{}", uuid::Uuid::new_v4().simple()));
    let mut engine = VirgoEngine::new(&tmp).expect("engine init");
    let starter = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("starter-campaigns")
        .join("ashfall-citadel");
    let import = engine.import_dir(&starter).expect("import starter");
    let snap = engine
        .start_new_game(&import.module_id, "bg_exiled_knight", "Kaelen", "Slot E")
        .expect("start game");

    // Buy a health potion (12g from 25g -> 13g)
    let after_buy = engine.buy_item(&snap.save_id, "health_potion").expect("buy potion");
    assert_eq!(after_buy.character.gold, 13);

    // Sell health potion back for 50% (12 / 2 = 6g -> 19g)
    let after_sell = engine.sell_item(&snap.save_id, "health_potion").expect("sell potion");
    assert_eq!(after_sell.character.gold, 19);

    // Quest item cannot be sold
    assert!(engine.sell_item(&snap.save_id, "broken_signet").is_err());

    // Verify XP & multi-level-up math directly
    let mut ch = after_sell.character;
    assert_eq!(award_xp(&mut ch, 320), Some(3)); // Lv1->2 (100), Lv2->3 (200), 20 leftover
    assert_eq!(ch.level, 3);
    assert_eq!(ch.xp, 20);
    assert_eq!(ch.unspent_stat_points, 2);
    assert_eq!(ch.max_hp, snap.character.max_hp + 8);

    // Undo fails cleanly when no previous turn snapshot exists
    assert!(engine.undo_last_turn(&snap.save_id).is_err());
    let _ = StatKind::Cha;
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn module_progress_flowchart_jump_fork_and_kunci_induk_economy_work() {
    use std::collections::HashSet;
    use virgo_core::models::CampaignMode;

    let tmp = std::env::temp_dir().join(format!("virgo_meta_{}", uuid::Uuid::new_v4().simple()));
    let mut engine = VirgoEngine::new(&tmp).expect("engine init");
    let kunci = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("starter-campaigns")
        .join("kunci-induk");
    let import = engine.import_dir(&kunci).expect("import kunci-induk");
    assert!(
        import.issues.is_empty(),
        "expected 0 validation issues, got {:?}",
        import.issues
    );

    let module = engine.get_module(&import.module_id).expect("get module");
    assert_eq!(module.manifest.mode, CampaignMode::Narrative);
    assert_eq!(module.manifest.currency_label, "K");
    assert_eq!(module.manifest.hp_label, "Composure");

    // Verify all 8 equipment slots have at least one item
    let slots: HashSet<_> = module.items.values().filter_map(|i| i.slot).collect();
    assert_eq!(slots.len(), 8, "expected all 8 equipment slots populated");

    // Start game, take early ending route ("tolak_peran" -> end_bukan_urusanku)
    let bg = module.backgrounds[0].id.clone();
    let s1 = engine
        .start_new_game(&import.module_id, &bg, "Raka", "Run 1")
        .expect("start game");
    let _ = engine
        .choose_option_deterministic(&s1.save_id, "tolak_peran")
        .expect("take early ending");

    // Delete the save — module_progress MUST persist!
    engine.db.delete_save(&s1.save_id).expect("delete save");
    let fc = engine
        .get_module_flowchart(&import.module_id)
        .expect("get flowchart");
    assert_eq!(fc.progress.total_endings, 7);
    assert_eq!(fc.progress.unlocked_endings.len(), 1);
    assert_eq!(fc.progress.unlocked_endings[0].id, "end_bukan_urusanku");
    assert!(fc.progress.visited_scenes.contains(&"ch01_gerbang".to_string()));
    assert!(!fc.edges.is_empty());

    // Jump & Fork back to ch01_gerbang and verify income payout on terima_kunci
    let forked = engine
        .fork_from_branch(&import.module_id, "ch01_gerbang", "Retry")
        .expect("fork from branch");
    let after_accept = engine
        .choose_option_deterministic(&forked.save_id, "terima_kunci")
        .expect("accept key");
    assert_eq!(after_accept.character.gold, 250); // 150 starting + 100 operational

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn ai_proposed_loot_and_effects_validate_correctly() {
    use virgo_core::collect_validated_ai_effects;
    use virgo_core::models::{EffectOp, ProposedEffect};

    let tmp = std::env::temp_dir().join(format!("virgo_loot_{}", uuid::Uuid::new_v4().simple()));
    let mut engine = VirgoEngine::new(&tmp).expect("engine init");
    let kunci = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("starter-campaigns")
        .join("kunci-induk");
    let import = engine.import_dir(&kunci).expect("import kunci-induk");
    let module = engine.get_module(&import.module_id).expect("get module");

    let proposed = vec![
        ProposedEffect {
            kind: "add_item".to_string(),
            id: "blazer_kasual".to_string(),
            value: serde_json::json!(1),
        },
        ProposedEffect {
            kind: "add_item".to_string(),
            id: "boba_brown_sugar".to_string(),
            value: serde_json::json!(2),
        },
        ProposedEffect {
            kind: "add_item".to_string(),
            id: "nonexistent_item".to_string(),
            value: serde_json::json!(1),
        },
        ProposedEffect {
            kind: "add_gold".to_string(),
            id: String::new(),
            value: serde_json::json!(40),
        },
        ProposedEffect {
            kind: "add_hp".to_string(),
            id: String::new(),
            value: serde_json::json!(-5),
        },
    ];

    // On check pass: valid equip + consumable + gold + hp change all accepted; invalid rejected.
    let pass_ops = collect_validated_ai_effects(&proposed, &module, 100, true);
    assert_eq!(pass_ops.len(), 4);
    assert!(pass_ops.iter().any(|o| matches!(o, EffectOp::AddItem { id, count: 1 } if id == "blazer_kasual")));
    assert!(pass_ops.iter().any(|o| matches!(o, EffectOp::AddItem { id, count: 2 } if id == "boba_brown_sugar")));

    // On check fail: rewards blocked, penalty HP loss still allowed.
    let fail_ops = collect_validated_ai_effects(&proposed, &module, 100, false);
    assert_eq!(fail_ops.len(), 1);
    assert!(matches!(fail_ops[0], EffectOp::AddHp { amount: -5 }));

    let _ = std::fs::remove_dir_all(&tmp);
}
