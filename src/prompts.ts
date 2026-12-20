export const GEMINI_PROMPT_1 = `Follow VIRGO.md strictly. You are a novelist and game designer creating a modular story pack for the Virgo RPG engine (Rust DnD-Lite).
Generate these 6 files cleanly in separate Markdown code blocks:

Theme / Premise: [INSERT GENRE, SETTING, AND PREMISE]
Language: [English or Bahasa Indonesia]

1. manifest.md (YAML frontmatter between --- lines)
   Required: id (kebab-case), title, version, author, language, genre, accent_color (hex), start_scene, inventory_mode ("slots" | "weight"), inventory_capacity (20), starting_gold (25).
   Follow with a 2-sentence synopsis below ---.

2. world.md — World lore, tone, factions, and novel-style pacing rules for the AI GM.
3. backgrounds.md — 2 playable backgrounds (## bg_<id>): name, portrait_prompt, stats ({ STR, DEX, CON, INT, WIS, CHA }), max_hp, starting_equipment, starting_inventory, starting_flags, bio (|).
   Valid slots: head, body, main_hand, off_hand, hands, feet, accessory_1, accessory_2.
4. npcs.md — 2-4 NPCs (## <id>): name, role, initial_disposition, voice, bio.
5. items.md — Items (## <id>): name, category, slot, rarity, weight, stackable, damage_dice, attack_stat, ac_bonus, bonuses, value, heal_hp, image_prompt, description.
6. flags.md — Flags (## <id>): type ("bool"|"number"|"string"), default, visible_in_journal, journal_label.`;

export const GEMINI_PROMPT_2 = `Now generate chapters/01_prologue.md following VIRGO.md strictly using ONLY the item IDs, flag IDs, and start_scene declared above.

Storytelling rules (Novel-Style Multi-Beat):
- Every scene's ### Narration MUST be 3 to 5 rich paragraphs (250–450 words).
- Include sensory grounding, physical action, atmosphere, internal reaction, and natural NPC dialogue.
- Handle minor routine beats automatically inside narration; pause only at meaningful choices.

Schema per scene:
- ## <scene_id>
- Metadata bullets: title, chapter, image_prompt, optional on_enter, optional gm_notes, optional combat block (name, max_hp, ac, attack_bonus, damage_dice, flee_dc, gold_reward, loot, victory_scene, defeat_scene, flee_scene).
- ### Narration — 3–5 paragraphs of immersive prose.
- ### Choices — YAML list with id, label, optional condition (flag.<id>, item.<id>, gold, hp, ac, mod.<STR>), optional check ({ stat, dc }), optional effects, optional on_success / on_failure, optional next_scene.

Ensure every next_scene, victory_scene, defeat_scene, and flee_scene matches a declared ## <scene_id>.`;

export const ZIP_CHECKLIST_TREE = `my-story.zip
├── manifest.md
├── world.md
├── backgrounds.md
├── npcs.md
├── items.md
├── flags.md
├── chapters/
│   ├── 01_prologue.md
│   └── 02_next.md
└── assets/ (optional)`;
