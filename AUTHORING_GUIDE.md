# Virgo — Gemini Authoring Guideline Kit

Use these copy-paste prompts in the **Gemini App** to generate modular `.zip` story packs that pass Virgo's Rust validator on the first try.

## ZIP Folder Structure
```text
my-story.zip
├── manifest.md
├── world.md
├── backgrounds.md
├── npcs.md
├── items.md
├── flags.md
├── chapters/
│   ├── 01_prologue.md
│   └── 02_next.md
└── assets/ (optional pre-bundled images)
```

---

## Prompt 1 — Core Story Files (Copy into Gemini App)

```text
You are a game designer creating a modular story pack for the Virgo RPG engine (Rust DnD-Lite).
Generate the following 6 files cleanly in separate Markdown code blocks using the exact schemas below.

Theme / Premise: [INSERT YOUR GENRE, SETTING, AND STORY IDEA]
Language: [English or Bahasa Indonesia]

1. manifest.md (YAML frontmatter between --- lines)
   Required keys: id (kebab-case), title, version, author, language, genre, accent_color (hex), start_scene, inventory_mode ("slots" or "weight"), inventory_capacity (20), starting_gold (25).
   Follow with a 2-sentence synopsis below the closing ---.

2. world.md
   Concise world lore, tone, factions, and GM guidelines.

3. backgrounds.md (2 playable backgrounds using `## bg_<id>` headers)
   Bullet keys: name, portrait_prompt, stats ({ STR, DEX, CON, INT, WIS, CHA }), max_hp, starting_equipment (list of slot: item_id), starting_inventory (list of item_id: qty), starting_flags (list of flag_id: value), bio (|).
   Valid slots: head, body, main_hand, off_hand, hands, feet, accessory_1, accessory_2.

4. npcs.md (2-4 NPCs using `## <id>` headers)
   Bullet keys: name, role, initial_disposition, voice, bio.

5. items.md (using `## <id>` headers)
   Bullet keys: name, category (weapon|armor|consumable|quest|misc), slot (if equippable), rarity (common|uncommon|rare|epic|legendary), weight, stackable (bool), damage_dice (e.g. "1d8"), attack_stat (STR|DEX|INT|WIS|CHA), ac_bonus (number), bonuses ({ STR: 1 }), value, heal_hp (e.g. "2d4+2"), image_prompt, description.

6. flags.md (using `## <id>` headers)
   Bullet keys: type ("bool"|"number"|"string"), default, visible_in_journal (bool), journal_label.

Keep every item_id and flag_id consistent across all files.
```

---

## Prompt 2 — Modular Chapter Builder (Copy into Gemini App)

```text
Now generate `chapters/01_prologue.md` using ONLY the item IDs, flag IDs, and start_scene declared above.
Format each scene with:
- `## <scene_id>`
- Bullet metadata: title, chapter, image_prompt, optional on_enter (list of effects), optional gm_notes, optional combat block (name, max_hp, ac, attack_bonus, damage_dice, flee_dc, gold_reward, loot, victory_scene, defeat_scene, flee_scene).
- `### Narration` followed by atmospheric story prose.
- `### Choices` followed by a YAML list of choices:
  - id, label, optional condition (using `flag.<id>`, `item.<id>`, `equipped.<id>`, `gold`, `hp`, `ac`, `stat.<STR>`, `mod.<STR>`), optional check ({ stat, dc }), optional effects, optional on_success / on_failure (with next_scene inside), optional next_scene.

Ensure every next_scene, victory_scene, defeat_scene, and flee_scene matches a declared `## <scene_id>` (including an ending scene with `is_ending: true`).
```
