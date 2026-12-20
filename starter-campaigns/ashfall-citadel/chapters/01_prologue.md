## ch01_gate
- title: "The Soot-Stained Gate"
- chapter: "Chapter 1: Ashfall"
- image_prompt: "towering obsidian medieval gate in ash rain, glowing torches, dark fantasy"
- on_enter:
  - set_flag: { visited_gate: true }
- gm_notes: |
  Captain Varek is exhausted and suspicious. He respects coin, quiet grit, or proof of noble blood.

### Narration
Ash drifts lazily across the iron portcullis. Two lantern-lit guards step forward, halberds lowered, their breath fogging in the ember-lit dusk. Captain Varek taps a gloved gauntlet against the gatepost.

"Name your business, traveler. The citadel seals at midnight."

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

## ch01_guard_skirmish
- title: "Steel at the Portcullis"
- chapter: "Chapter 1: Ashfall"
- image_prompt: "medieval gate guard drawing halberd in ash storm, torchlight, dark fantasy combat"
- combat:
    name: "Ashfall Gate Guard"
    max_hp: 16
    ac: 13
    attack_bonus: 3
    damage_dice: "1d6+1"
    flee_dc: 12
    gold_reward: 12
    loot:
      health_potion: 1
    victory_scene: "ch01_courtyard"
    defeat_scene: "end_fallen"
    flee_scene: "ch01_gate"

### Narration
The guard snarls and lunges forward with the butt of his halberd! Sparks scatter across the wet flagstones as you draw your steel.

### Choices
- id: "bracing"
  label: "Stand your ground"
  next_scene: "ch01_courtyard"

## ch01_courtyard
- title: "The Lantern Courtyard"
- chapter: "Chapter 1: Ashfall"
- image_prompt: "dark fantasy castle courtyard glowing forge smithy ash falling night"
- gm_notes: |
  Blacksmith Orin greets the player near the roaring forge.

### Narration
The heavy iron portcullis grinds shut behind you. Ahead, the warm orange glow of Blacksmith Orin's forge spills across the courtyard, illuminating stacked shields and drifting ash.

### Choices
- id: "talk_orin"
  label: "Approach Blacksmith Orin by the forge"
  next_scene: "end_demo_clear"

## ch01_secret_passage
- title: "The Warden's Postern"
- chapter: "Chapter 1: Ashfall"
- image_prompt: "hidden narrow stone staircase lit by brass lantern, ancient gold crest door, dark fantasy"
- gm_notes: |
  Varek recognizes the cracked phoenix crest and silently unlocks the side passage.

### Narration
Varek's eyes lock onto the fractured phoenix crest. Without a word, he waves the guards back and unlocks a narrow iron postern hidden beneath the gate arch.

"Follow the lantern-line to the forge," he murmurs. "Keep that ring out of sight."

### Choices
- id: "enter_courtyard"
  label: "Slip through the hidden passage"
  next_scene: "ch01_courtyard"

## end_demo_clear
- title: "Dawn Over the Forge"
- chapter: "Chapter 1: Complete"
- is_ending: true
- image_prompt: "dawn sunlight breaking through ash clouds over a medieval obsidian fortress"

### Narration
Orin lays a fresh whetstone beside your blade. "You made it inside, traveler. Most never get past the ash." Your first chapter in the Ashfall Citadel concludes here.

### Choices
- id: "replay"
  label: "Return to the Soot-Stained Gate"
  next_scene: "ch01_gate"

## end_fallen
- title: "Claimed by the Ash"
- chapter: "Ending: Fallen"
- is_ending: true
- image_prompt: "dropped sword buried in drifting gray ash under dying lantern light"

### Narration
Cold flagstones rise to meet you as the lantern light fades behind falling ash. Your chronicle ends at the gates of Ashfall.

### Choices
- id: "retry"
  label: "Awaken back at the Gate"
  effects:
    - add_hp: 20
  next_scene: "ch01_gate"
