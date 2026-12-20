## ch01_gate
- title: "The Soot-Stained Gate"
- chapter: "Chapter 1: Ashfall"
- image_prompt: "towering obsidian medieval gate in ash rain, glowing torches, dark fantasy"
- on_enter:
  - set_flag: { visited_gate: true }
- gm_notes: |
  Captain Varek is exhausted and suspicious. He respects quiet grit, coin, or proof of noble blood.

### Narration
Ash drifts lazily across the iron portcullis like gray snow shaken from a dying hearth. Below the towering basalt arches of the Ashfall Citadel, rainwater pools black between cracked flagstones, carrying the sharp, metallic scent of wet rust and cold woodsmoke. Your cloak hangs heavy across your shoulders, damp with evening fog that curls up from the mountain pass behind you.

From beneath the recessed alcove of the gatehouse, a shutter scrapes open and two lantern-lit halberdiers step into the pale amber circle of torchlight. Their steel plates are dulled with soot rather than polished for ceremony, and the points of their weapons lower just enough to bar your path without inviting a duel they are too tired to fight. One of them exhales a slow plume of steam and shifts his gloved grip along the ashwood shaft.

A third figure follows, limping slightly on his left heel. His tabard bears the faded emblem of the Iron Order, stitched over twice with coarse black thread. He halts a pace beyond the iron bars, raising a hooded lantern so its trembling flame catches the line of your jawline and the worn hilt strapped at your hip. His eyes linger on the empty switchback behind you—save for drifting cinders—before settling back on your face.

"Name your business, traveler," Captain Varek says, his voice raspy from too many cold watches and too many liars. He taps a scarred gauntlet once against the soot-stained gatepost. "The citadel seals before the second bell, and we stopped welcoming stragglers who bring nothing but rumors and hungry bellies."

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
The nearest halberdier does not wait for Varek's permission. With a sharp curse swallowed by the drumming rain, he whips the iron-shod butt of his polearm toward your ribs. The blow knocks a ragged gasp from your lungs and sends you skidding half a step back across the slick cobblestones, boots scraping for traction.

Sparks scatter violently into the mist as steel clears leather. Varek backs into the archway shadow, hand resting on his whistle, his expression hardening into cold professional calculation. "You wanted the citadel's attention," he murmurs over the clang of iron. "Keep your footing, stranger—my men don't leave loose ends outside the wall."

### Choices
- id: "bracing"
  label: "Stand your ground"
  next_scene: "ch01_courtyard"

## ch01_courtyard
- title: "The Lantern Courtyard"
- chapter: "Chapter 1: Ashfall"
- image_prompt: "dark fantasy castle courtyard glowing forge smithy ash falling night"
- gm_notes: |
  Blacksmith Orin greets the player near the roaring forge. He knows rumors about the Ember Spire and notices the Broken Signet if asked.

### Narration
The heavy iron portcullis grinds shut behind you, chains rattling in the rain-soaked stonework until the final lock drops with a hollow boom. Just like that, the howling pass disappears behind six feet of basalt and wrought iron, leaving only the muted hiss of ash hitting hot slate.

Ahead, the courtyard opens like a lung carved from dark granite. Wet banners hang limp along the parapet while orange warmth spills across the stones from a covered smithy tucked against the eastern keep. The steady ring of hammer on anvil cuts cleanly through the dusk—patient, rhythmic, almost comforting after the cold silence of the road.

Near the roaring mouth of the forge stands a broad-shouldered smith whose leather apron shines with soot and linseed oil. He pauses mid-strike as you approach, lifting his tongs to study your silhouette against the lantern-lit gate behind you. Sparks drift past his beard like trapped fireflies.

"Another stray from the lower road," Blacksmith Orin rumbles, his voice deep enough to vibrate beneath your boots. He gestures toward a scarred oak bench beside the glowing coals. "Leave your pack where it won't catch an ember, friend. You look like someone who walked far enough to forget why you started."

### Choices
- id: "talk_orin"
  label: "Sit by the forge and speak with Orin"
  next_scene: "end_demo_clear"

## ch01_secret_passage
- title: "The Warden's Postern"
- chapter: "Chapter 1: Ashfall"
- image_prompt: "hidden narrow stone staircase lit by brass lantern, ancient gold crest door, dark fantasy"
- gm_notes: |
  Varek recognizes the cracked phoenix crest and silently unlocks the side passage.

### Narration
For a heartbeat, not a single drop of rain seems to fall between you and the portcullis. Varek's gaze drops to the fractured phoenix crest resting in your palm, and the weary indifference drains cleanly from his features. The nearest halberdier begins to speak, only to catch the sharp flick of his captain's gauntlet demanding silence.

Without a word, Varek unlocks a narrow iron postern half-buried inside the shadow of the western buttress. Rust flakes away along the hinges as the heavy slab swings inward, revealing a cramped limestone stairwell breathing out warm air laced with tallow smoke and dry dust. It smells centuries older than the watchtower above.

He steps aside so you can slip past, briefly lowering his lantern so the light dies behind both of you. "Follow the brass markers until you hear the hammer," he whispers, his breath brushing your ear before he draws the door halfway shut. "And for the sake of whatever gods still watch this ashheap, keep that ring out of sight until you know who owns the keep tonight."

### Choices
- id: "enter_courtyard"
  label: "Descend the hidden stair toward the forge"
  next_scene: "ch01_courtyard"

## end_demo_clear
- title: "Dawn Over the Forge"
- chapter: "Chapter 1: Complete"
- is_ending: true
- image_prompt: "dawn sunlight breaking through ash clouds over a medieval obsidian fortress"

### Narration
Hours slip quietly past the roar of the forge while ash cools to pale velvet across the courtyard parapet. Orin listens more than he speaks, nodding once in a while as the fire settles down to a deep pulsing bed of amber coals. When the first thin ribbon of silver daylight finally tears through the cloudbank above the Ember Spire, he sets a fresh whetstone neatly beside your blade.

"You made it inside, traveler," the smith says softly, resting both soot-darkened fists on the edge of the anvil. "Most who climb the pass leave nothing behind except bootprints the wind erases before dawn. Rest while the coals still hold their heat—the keep remembers every face that crosses that gate."

Outside the smithy archway, horns echo faintly from the high ramparts. Your first chapter in the Ashfall Citadel comes to a close, though the deeper halls of the fortress remain shrouded in smoke and rumor.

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
The wet flagstones rush upward faster than your numb hands can catch them. Iron clatters somewhere just out of reach, its echo fading swiftly beneath the drumming sleet and the ragged rhythm of your own breath. Around you, the watchmen lower their halberds with quiet, practiced restraint—not hatred, only the grim finality of another name scratched from the ledger before dawn.

Above the battlements, lantern flames blur into drifting halos of antique gold. Gray ash settles softly across your cloak until the cold no longer hurts, and your chronicle ends outside the walls of Ashfall.

### Choices
- id: "retry"
  label: "Awaken back at the Gate"
  effects:
    - add_hp: 20
  next_scene: "ch01_gate"
