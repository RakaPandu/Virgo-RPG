# VIRGO.md — Story Pack Authoring Guideline

> **Upload or paste this entire file into the Gemini App** before generating a campaign for **Virgo** (Android RPG AI Storymaker powered by the `virgo-core` deterministic Rust engine).

---

## 1. Core Storytelling Philosophy (Novel-Style Multi-Beat)

Virgo is designed to feel like reading and steering an interactive **dark fantasy novel** (inspired by NovelAI), **not** a choppy chatbot that asks a question after every sentence.

### Mandatory Prose & Pacing Rules
1. **Length per Scene / Turn:** Every `### Narration` block MUST be **3 to 5 rich paragraphs (250–450 words)**.
2. **Multi-Beat Progression:** Cover the full dramatic beat in one sweep—atmosphere, physical movement, sensory details (smell, sound, lighting, texture), internal reaction, and **natural NPC dialogue**—before pausing at a meaningful decision point.
3. **Do Not Over-Prompt:** Handle minor routine transitions inside the narration (e.g., walking across a bridge, sheathing a blade, exchanging small talk). Only present `### Choices` when the player faces a genuine turning point, moral fork, skill check, or tactical encounter.
4. **Show, Don't Summarize:** Avoid generic filler like *"You walk into the room and see a guard."* Instead, describe the wet iron smell, the scrape of steel on stone, the flickering torchlight across exhausted eyes, and the weight of the silence.
5. **Consistent Language:** Write the entire story pack in the language requested by the user (English or Bahasa Indonesia). Keep all YAML keys, IDs, and condition syntax in **lowercase ASCII / English** as specified below.

---

## 2. Story Pack Folder Structure (`.zip`)

```text
my-campaign.zip
├── manifest.md          # Campaign metadata, theme accent, starting scene, rules config
├── world.md             # Lore, tone, factions, writing rules for the AI GM
├── backgrounds.md       # Playable character presets (stats, starting gear, bio)
├── npcs.md              # NPC profiles, voices, dispositions
├── items.md             # Weapons, armor, consumables, quest items, stat bonuses
├── flags.md             # Typed story flags (bool, number, string)
├── chapters/
│   ├── 01_prologue.md   # Branching scenes, DC checks, combat triggers
│   ├── 02_act_one.md
│   └── 99_endings.md
└── assets/              # (Optional) Pre-bundled artwork
    ├── cover.jpg
    ├── portraits/<background_id>.jpg
    └── scenes/<scene_id>.jpg
```

---

## 3. Strict File Schemas (Validated by Rust on Import)

### 3.1 `manifest.md`
Uses YAML frontmatter between `---` lines, followed by a 2-sentence synopsis.
```markdown
---
id: "ashfall-citadel"        # kebab-case unique ID
title: "The Ashfall Citadel"
version: "1.0.0"
author: "Raka"
language: "en"               # "en" | "id"
genre: "Dark Fantasy"
accent_color: "#C85A32"      # Hex color for chapter badge & HP accent
start_scene: "ch01_gate"     # Must match a ## <scene_id> in chapters/*.md
mode: "combat"               # "combat" (default) | "narrative" (non-combat social/drama/mystery)
hp_label: "HP"               # e.g. "HP" | "Composure" | "Energy" | "Mood"
currency_label: "g"          # e.g. "g" | "Credits" | "K" | "Rp"
slot_labels:                 # optional overrides for the 8 equipment slots
  head: "Head"
  body: "Body"
  main_hand: "Main Hand"
  off_hand: "Off Hand"
  hands: "Hands"
  feet: "Feet"
  accessory_1: "Ring 1"
  accessory_2: "Ring 2"
inventory_mode: "slots"      # "slots" | "weight"
inventory_capacity: 20
starting_gold: 25
---
Short atmospheric synopsis displayed on the Library card.
```

### 3.2 `world.md`
Freeform Markdown read by the AI Game Master on every online turn. Include:
- Setting atmosphere & magic/tech rules
- Key factions & conflicts
- Narrative tone & style reminders (e.g., grounded, gritty, poetic, noir)

### 3.3 `backgrounds.md`
Each playable origin starts with `## bg_<id>`.
```markdown
## bg_exiled_knight
- name: "Exiled Knight"
- portrait_prompt: "weathered knight in dark iron cloak, obsidian citadel, oil painting"
- stats: { STR: 15, DEX: 11, CON: 14, INT: 10, WIS: 12, CHA: 10 }
- max_hp: 24
- starting_equipment:
  - main_hand: "rusted_longsword"
  - body: "chainmail_hauberk"
- starting_inventory:
  - health_potion: 2
  - broken_signet: 1
- starting_flags:
  - origin_noble: true
- bio: |
  Stripped of your crest after refusing a royal purge, you arrive with only steel and scars.
```
**Valid Equipment Slots:** `head`, `body`, `main_hand`, `off_hand`, `hands`, `feet`, `accessory_1`, `accessory_2`.

### 3.4 `npcs.md`
Use `tier: "main"` for story-critical characters (they receive **original custom character portraits**), and `tier: "minor"` for generic/background characters (they use **neutral stock portraits** without distinctive facial features—never waste unique portraits on guards, crowds, citizens, or unnamed nobles!).
```markdown
## varek
- name: "Captain Varek"
- tier: "main"               # "main" (original portrait) | "minor" (stock portrait)
- role: "Gatekeeper of the Iron Order"
- portrait_prompt: "weathered gatekeeper captain in dark steel plate, lantern light, oil painting"
- initial_disposition: "Wary"
- voice: "Raspy, clipped, tired of liars."
- bio: "A veteran captain who has buried too many recruits outside the portcullis."

## city_guard
- name: "Iron Order Watchman"
- tier: "minor"
- stock_portrait: "guard"    # guard | citizen | noble | merchant | bandit | default
- role: "Gate Guard"
- initial_disposition: "Wary"
- voice: "Terse, dutiful."
- bio: "Anonymous armored halberdier assigned to the outer wall."
```
**Portrait Policy for Gemini App:**
- **Main NPCs (`tier: "main"`):** Always write a specific `portrait_prompt` and save/generate an original portrait at `assets/npcs/<npc_id>.jpg`.
- **Original Female Main NPCs — 7-Expression Set:** For story-critical female original NPCs, generate **7 consistent expression portraits** keeping the exact same face, hairstyle, outfit, lighting, and framing, saved as:
  - `assets/npcs/<npc_id>_neutral.jpg`
  - `assets/npcs/<npc_id>_happy.jpg`
  - `assets/npcs/<npc_id>_angry.jpg`
  - `assets/npcs/<npc_id>_sad.jpg`
  - `assets/npcs/<npc_id>_surprised.jpg`
  - `assets/npcs/<npc_id>_blushing.jpg`
  - `assets/npcs/<npc_id>_smug.jpg`
  *(Virgo's AI GM automatically switches the portrait expression each turn based on `npc_dialogue[].emotion`, falling back to `neutral` / `<npc_id>.jpg` if any expression file is omitted.)*
- **Minor / Unnamed NPCs (`tier: "minor"` or background crowd, guards, citizens, unknown nobles):** Never request or invent distinctive facial portraits; mark `tier: "minor"` and assign a `stock_portrait` archetype (`guard`, `citizen`, `noble`, `merchant`, `bandit`, `default`).

### 3.5 `items.md`
```markdown
## rusted_longsword
- name: "Rusted Longsword"
- category: "weapon"         # weapon | armor | consumable | quest | misc
- slot: "main_hand"          # optional; omit for non-equippable items
- rarity: "common"           # common | uncommon | rare | epic | legendary
- weight: 3
- stackable: false
- damage_dice: "1d8"         # format: XdY, XdY+Z, or XdY-Z
- attack_stat: "STR"         # STR | DEX | INT | WIS | CHA
- ac_bonus: 0                # armor only
- bonuses: { STR: 1 }        # optional stat bonuses when equipped
- value: 15
- image_prompt: "weathered medieval longsword, obsidian background, fantasy RPG icon"
- description: "Notched along the fuller, yet still balanced for a killing stroke."

## health_potion
- name: "Crimson Draught"
- category: "consumable"
- rarity: "common"
- weight: 1
- stackable: true
- heal_hp: "2d4+2"
- value: 12
- stock_image: "stock_consumable"
- description: "Restores vitality with a sharp taste of iron and cloves."
```

**Item, Weapon & Armor Artwork Policy for Gemini App:**
- **`common` & `uncommon` items:** Never request unique generated images; assign `stock_image` (`stock_weapon`, `stock_armor`, `stock_consumable`, `stock_quest`, `stock_misc`).
- **`rare`, `epic`, & `legendary` items:** Always write a distinctive `image_prompt` and save/generate unique artwork at `assets/items/<item_id>.jpg`.

### 3.6 `flags.md`
Every flag used anywhere in conditions or effects **must** be declared here first.
```markdown
## gate_bribed
- type: "bool"               # "bool" | "number" | "string"
- default: false
- visible_in_journal: true
- journal_label: "Bribed the Ashfall Gatekeeper"

## faction_iron_trust
- type: "number"
- default: 0
- visible_in_journal: true
- journal_label: "Iron Order Trust"

## secret_betrayer
- type: "string"
- default: "unknown"
- visible_in_journal: false  # Hidden from player without spoiling
```

### 3.7 `chapters/*.md`
Each scene uses `## <scene_id>`, followed by metadata bullets, `### Narration` (3–5 rich paragraphs!), and `### Choices` (YAML sequence).

**Condition DSL allowed tokens:**
- `flag.<id>`, `item.<id>`, `equipped.<id>`, `stat.<STR..CHA>`, `mod.<STR..CHA>`, `hp`, `max_hp`, `ac`, `gold`
- Operators: `==`, `!=`, `>=`, `<=`, `>`, `<`, `&&`, `||`, `!`, `( ... )`

**Allowed effects:**
- `set_flag: { <flag_id>: true | false | "+1" | "-2" | "text" }`
- `add_item: { <item_id>: 1 }`
- `remove_item: { <item_id>: 1 }`
- `add_gold: -10` / `add_gold: 15`
- `add_hp: -3` / `add_hp: 10`

---

## 4. Exemplary Novel-Style Scene (`chapters/01_prologue.md`)

```markdown
## ch01_gate
- title: "The Soot-Stained Gate"
- chapter: "Chapter 1: Ashfall"
- image_prompt: "towering obsidian medieval gate in ash rain, glowing torches, dark fantasy"
- on_enter:
  - set_flag: { visited_gate: true }
- gm_notes: |
  Captain Varek is exhausted and suspicious. He respects quiet grit, coin, or proof of noble blood.

### Narration
Ash drifts lazily across the iron portcullis like gray snow from a dying hearth. Below the towering basalt arches of the Ashfall Citadel, rainwater pools black between cracked flagstones, carrying the sharp, metallic scent of wet rust and woodsmoke. Your cloak hangs heavy across your shoulders, damp with evening fog that curls out from the mountain pass behind you.

From beneath the recessed alcove of the gatehouse, a shutter scrapes open and two lantern-lit halberdiers step into the pale orange pool of torchlight. Their steel plates are dulled with soot rather than polished for ceremony, and the points of their weapons lower just enough to bar your path without inviting a duel they are too tired to fight. One of them breathes out a slow plume of steam and adjusts his grip on the ashwood shaft.

A third figure follows, limping slightly on his left heel. His tabard bears the faded emblem of the Iron Order, stitched over twice with coarse black thread. He pauses a pace beyond the portcullis bars, raising a hooded lantern so its trembling amber flame catches the edge of your jawline and the worn hilt at your belt. His eyes linger on the road behind you—empty save for drifting cinders—before settling back on your face.

"Name your business, traveler," Captain Varek says, his voice raspy from too many cold watches and too many liars. He taps a gloved gauntlet once against the soot-stained gatepost. "The citadel seals before the second bell, and we stopped taking stragglers who bring nothing but rumors and hungry bellies."

### Choices
- id: "bribe_guard"
  label: "Slip 10 gold to Captain Varek [10g]"
  condition: "gold >= 10 && flag.gate_bribed == false"
  effects:
    - add_gold: -10
    - set_flag: { gate_bribed: true, faction_iron_trust: "+1" }
  next_scene: "ch01_courtyard"

- id: "intimidate_guard"
  label: "Step forward and demand entry [STR DC 13]"
  check: { stat: "STR", dc: 13 }
  on_success:
    - set_flag: { guards_feared: true }
    - next_scene: "ch01_courtyard"
  on_failure:
    - add_hp: -3
    - next_scene: "ch01_guard_skirmish"

- id: "show_signet"
  label: "Present the Broken Signet"
  condition: "item.broken_signet >= 1"
  effects:
    - set_flag: { used_signet: true, faction_iron_trust: "+2" }
  next_scene: "ch01_secret_passage"
```

---

## 5. Gemini App Authoring Prompts

### Prompt 1 — World & Core Files
> Follow `VIRGO.md` strictly. Create a new Virgo RPG story pack with premise: **[INSERT YOUR PREMISE & GENRE]** in **[English / Bahasa Indonesia]**. Output `manifest.md`, `world.md`, `backgrounds.md` (2 backgrounds), `npcs.md` (3 NPCs), `items.md` (6–10 items across weapon/armor/consumable/quest), and `flags.md` (typed bool/number/string flags) in separate code blocks. Keep every item ID and flag ID consistent.

### Prompt 2 — Long-Form Chapter Builder
> Now generate `chapters/01_prologue.md` following `VIRGO.md` strictly. Use ONLY the IDs declared above. Every scene's `### Narration` MUST be **3 to 5 rich paragraphs (250–450 words)** written in immersive novel style with sensory detail, natural NPC dialogue, and multi-beat pacing—closing cleanly at meaningful choices. Include at least one DC check, one flag/item-conditional choice, one turn-lite combat scene, and reachable ending scenes (`is_ending: true`).

---

## 6. Rust Validator Pre-Zip Checklist
Before zipping your story pack:
- [ ] `manifest.md` exists at the root with valid `id`, `title`, and `start_scene`.
- [ ] Every `flag.*` and `item.*` referenced in conditions/effects is declared in `flags.md` / `items.md`.
- [ ] Every `next_scene`, `victory_scene`, `defeat_scene`, and `flee_scene` exists as `## <scene_id>`.
- [ ] Equipment slots use only the 8 valid names (`head`, `body`, `main_hand`, `off_hand`, `hands`, `feet`, `accessory_1`, `accessory_2`).
- [ ] Dice expressions follow `XdY`, `XdY+Z`, or `XdY-Z`.
- [ ] YAML block scalars (`bio: |`, `gm_notes: |`) keep 2-space indentation on continuation lines.


---

## Meta-Progress, Ending Gallery & Economy Standard
- **`ending_tier` & `ending_hint`:** Optional metadata on `is_ending: true` scenes powering the spoiler-free **Ending Gallery** and auto-derived **Flag Tree / Story Map**.
- **8-Slot Shop Balance:** Provide buyable gear/outfits/accessories across all 8 equipment slots, with a 50% resale value (`quest` items cannot be sold).
- **Sustained Income Loop:** Pair Shop prices with reliable `add_gold` payouts in both chapter choices and `world.md` AI GM guidelines.
