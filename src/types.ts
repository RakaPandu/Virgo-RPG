export type StatKind = "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA";

export type EquipmentSlot =
  | "head"
  | "body"
  | "main_hand"
  | "off_hand"
  | "hands"
  | "feet"
  | "accessory_1"
  | "accessory_2";

export type ItemCategory = "weapon" | "armor" | "consumable" | "quest" | "misc";
export type ItemRarity = "common" | "uncommon" | "rare" | "epic" | "legendary";

export type SafetyThreshold =
  | "BlockLowAndAbove"
  | "BlockMediumAndAbove"
  | "BlockOnlyHigh"
  | "BlockNone";

export type LlmProvider = "gemini" | "open_ai_compatible";

export interface StatBlock {
  STR: number;
  DEX: number;
  CON: number;
  INT: number;
  WIS: number;
  CHA: number;
}

export interface FlagValue {
  type: "bool" | "number" | "string";
  value: boolean | number | string;
}

export interface DiceRollResult {
  label: string;
  expression: string;
  rolls: number[];
  dropped: number[];
  base_roll: number;
  stat_modifier: number;
  equip_bonus: number;
  flat_modifier: number;
  total: number;
  target_dc: number | null;
  success: boolean | null;
  partial_success?: boolean;
  is_nat_20: boolean;
  is_nat_1: boolean;
}

export interface ModuleSummary {
  id: string;
  title: string;
  version: string;
  author: string;
  genre: string;
  accent_color: string;
  synopsis: string;
  path: string;
  save_count: number;
  imported_at: string;
}

export interface SaveSummary {
  id: string;
  module_id: string;
  slot_name: string;
  character_name: string;
  current_scene_id: string;
  hp: number;
  max_hp: number;
  gold: number;
  updated_at: string;
}

export interface BackgroundDef {
  id: string;
  name: string;
  portrait_prompt: string;
  stats: StatBlock;
  max_hp: number;
  starting_equipment: Partial<Record<EquipmentSlot, string>>;
  starting_inventory: Record<string, number>;
  bio: string;
}

export interface ItemDef {
  id: string;
  name: string;
  category: ItemCategory;
  slot: EquipmentSlot | null;
  rarity: ItemRarity;
  weight: number;
  stackable: boolean;
  damage_dice: string | null;
  attack_stat: StatKind | null;
  ac_bonus: number;
  bonuses: Partial<Record<StatKind, number>>;
  value: number;
  heal_dice: string | null;
  image_prompt: string;
  description: string;
}

export interface NpcDef {
  id: string;
  name: string;
  role: string;
  initial_disposition: string;
  voice: string;
  bio: string;
}

export interface StoryModule {
  manifest: {
    id: string;
    title: string;
    version: string;
    author: string;
    genre: string;
    accent_color: string;
    synopsis: string;
    inventory_capacity: number;
  };
  backgrounds: BackgroundDef[];
  npcs: Record<string, NpcDef>;
  items: Record<string, ItemDef>;
}

export interface InventoryEntry {
  item_id: string;
  quantity: number;
}

export interface ResolvedChoice {
  id: string;
  label: string;
  enabled: boolean;
  check_stat: StatKind | null;
  check_dc: number | null;
  has_condition: boolean;
}

export interface CombatState {
  enemy_name: string;
  enemy_hp: number;
  enemy_max_hp: number;
  enemy_ac: number;
  round: number;
}

export interface NpcDialogueLine {
  speaker: string;
  line: string;
  emotion?: string | null;
}

export interface TurnLogEntry {
  id: string;
  turn_number: number;
  scene_id: string;
  player_action: string;
  narration: string;
  npc_dialogue: NpcDialogueLine[];
  dice_rolls: DiceRollResult[];
  created_at: string;
}

export interface VisibleFlagState {
  id: string;
  label: string;
  flag_type: "bool" | "number" | "string";
  value: FlagValue;
}

export type StoryArcPhase = "setup" | "rising_action" | "climax" | "finale";

export interface DynamicChoice {
  id: string;
  label: string;
  kind: string;
  check_stat: StatKind | null;
  check_dc: number | null;
  is_ending: boolean;
}

export interface EndingSummary {
  title: string;
  outcome: string;
  epilogue: string;
}

export type CampaignMode = "combat" | "narrative";

export interface CodexEntry {
  title: string;
  category: string;
  summary: string;
}

export interface GameStateSnapshot {
  save_id: string;
  slot_name: string;
  module_id: string;
  module_title: string;
  accent_color: string;
  mode: CampaignMode;
  hp_label: string;
  currency_label: string;
  slot_labels: Partial<Record<EquipmentSlot, string>>;
  character: {
    name: string;
    background_id: string;
    background_name: string;
    hp: number;
    max_hp: number;
    gold: number;
    level: number;
    xp: number;
    unspent_stat_points: number;
    base_stats: StatBlock;
  };
  effective_stats: StatBlock;
  equip_bonuses: Partial<Record<StatKind, number>>;
  ac: number;
  inventory: InventoryEntry[];
  inventory_used: number;
  inventory_capacity: number;
  equipment: Partial<Record<EquipmentSlot, string>>;
  current_scene: {
    id: string;
    title: string;
    chapter: string;
    image_prompt: string;
    narration: string;
    is_ending: boolean;
  };
  available_choices: ResolvedChoice[];
  dynamic_choices: DynamicChoice[];
  arc_phase: StoryArcPhase;
  turn_number: number;
  target_turns: number;
  ending_reached: EndingSummary | null;
  has_checkpoint: boolean;
  hero_points: number;
  pinned_memories: string[];
  story_summary: string;
  reputation_tags: string[];
  codex: CodexEntry[];
  shop_open: boolean;
  can_undo: boolean;
  day_number: number;
  time_of_day: string;
  next_level_xp: number;
  leveled_up_to: number | null;
  active_combat: CombatState | null;
  last_dice_rolls: DiceRollResult[];
  recent_logs: TurnLogEntry[];
  hidden_flag_count: number;
  visible_flags: VisibleFlagState[];
  offline_mode: boolean;
}

export interface AppConfig {
  llm_provider: LlmProvider;
  gemini_api_key: string;
  gemini_model: string;
  openai_base_url: string;
  openai_api_key: string;
  openai_model: string;
  safety_threshold: SafetyThreshold;
  cloudflare_account_id: string;
  cloudflare_api_token: string;
  cloudflare_model: string;
  auto_generate_art: boolean;
  offline_mode_default: boolean;
  narrative_font_size: "small" | "medium" | "large";
}

export interface ModelOption {
  id: string;
  label: string;
  description: string;
  supports_vision: boolean;
  long_context: boolean;
  recommended: boolean;
}

export interface ValidationIssue {
  file: string;
  context: string;
  message: string;
}

export interface ImportResult {
  module_id: string;
  title: string;
  issues: ValidationIssue[];
  gemini_fix_prompt: string | null;
}

export interface UnlockedEndingRecord {
  id: string;
  title: string;
  outcome: string;
  tier: string | null;
  epilogue: string;
  unlocked_at: string;
}

export interface ModuleProgress {
  module_id: string;
  unlocked_endings: UnlockedEndingRecord[];
  visited_scenes: string[];
  seen_flags: Record<string, string[]>;
  discovered_codex: CodexEntry[];
  total_endings: number;
  total_scenes: number;
  completion_percent: number;
}

export interface FlowchartNode {
  id: string;
  title: string;
  chapter: string;
  is_ending: boolean;
  ending_tier: string | null;
  ending_hint: string | null;
  visited: boolean;
  unlocked: boolean;
  has_snapshot: boolean;
  flags_touched: string[];
}

export interface FlowchartEdge {
  from_scene: string;
  to_scene: string;
  choice_label: string;
  kind: string;
  condition: string | null;
}

export interface FlowchartData {
  nodes: FlowchartNode[];
  edges: FlowchartEdge[];
  progress: ModuleProgress;
}

export function statMod(score: number): string {
  const m = Math.floor((score - 10) / 2);
  return m >= 0 ? `+${m}` : `${m}`;
}
