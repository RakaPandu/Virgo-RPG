use crate::dice::DiceRollResult;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 6 DnD-Lite ability scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum StatKind {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
}

impl StatKind {
    pub const ALL: [StatKind; 6] = [
        StatKind::Str,
        StatKind::Dex,
        StatKind::Con,
        StatKind::Int,
        StatKind::Wis,
        StatKind::Cha,
    ];

    pub fn from_str_insensitive(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "STR" => Some(Self::Str),
            "DEX" => Some(Self::Dex),
            "CON" => Some(Self::Con),
            "INT" => Some(Self::Int),
            "WIS" => Some(Self::Wis),
            "CHA" => Some(Self::Cha),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Str => "STR",
            Self::Dex => "DEX",
            Self::Con => "CON",
            Self::Int => "INT",
            Self::Wis => "WIS",
            Self::Cha => "CHA",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatBlock {
    #[serde(rename = "STR", default = "default_stat")]
    pub str_stat: i32,
    #[serde(rename = "DEX", default = "default_stat")]
    pub dex_stat: i32,
    #[serde(rename = "CON", default = "default_stat")]
    pub con_stat: i32,
    #[serde(rename = "INT", default = "default_stat")]
    pub int_stat: i32,
    #[serde(rename = "WIS", default = "default_stat")]
    pub wis_stat: i32,
    #[serde(rename = "CHA", default = "default_stat")]
    pub cha_stat: i32,
}

fn default_stat() -> i32 {
    10
}

impl Default for StatBlock {
    fn default() -> Self {
        Self {
            str_stat: 10,
            dex_stat: 10,
            con_stat: 10,
            int_stat: 10,
            wis_stat: 10,
            cha_stat: 10,
        }
    }
}

impl StatBlock {
    pub fn get(&self, kind: StatKind) -> i32 {
        match kind {
            StatKind::Str => self.str_stat,
            StatKind::Dex => self.dex_stat,
            StatKind::Con => self.con_stat,
            StatKind::Int => self.int_stat,
            StatKind::Wis => self.wis_stat,
            StatKind::Cha => self.cha_stat,
        }
    }

    pub fn add_assign(&mut self, kind: StatKind, delta: i32) {
        match kind {
            StatKind::Str => self.str_stat += delta,
            StatKind::Dex => self.dex_stat += delta,
            StatKind::Con => self.con_stat += delta,
            StatKind::Int => self.int_stat += delta,
            StatKind::Wis => self.wis_stat += delta,
            StatKind::Cha => self.cha_stat += delta,
        }
    }

    pub fn modifier(score: i32) -> i32 {
        (score - 10).div_euclid(2)
    }

    pub fn get_mod(&self, kind: StatKind) -> i32 {
        Self::modifier(self.get(kind))
    }
}

/// 8 DnD-Lite equipment slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipmentSlot {
    Head,
    Body,
    MainHand,
    OffHand,
    Hands,
    Feet,
    Accessory1,
    Accessory2,
}

impl EquipmentSlot {
    pub const ALL: [EquipmentSlot; 8] = [
        EquipmentSlot::Head,
        EquipmentSlot::Body,
        EquipmentSlot::MainHand,
        EquipmentSlot::OffHand,
        EquipmentSlot::Hands,
        EquipmentSlot::Feet,
        EquipmentSlot::Accessory1,
        EquipmentSlot::Accessory2,
    ];

    pub fn from_str_insensitive(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "head" => Some(Self::Head),
            "body" => Some(Self::Body),
            "main_hand" => Some(Self::MainHand),
            "off_hand" => Some(Self::OffHand),
            "hands" => Some(Self::Hands),
            "feet" => Some(Self::Feet),
            "accessory_1" => Some(Self::Accessory1),
            "accessory_2" => Some(Self::Accessory2),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Body => "body",
            Self::MainHand => "main_hand",
            Self::OffHand => "off_hand",
            Self::Hands => "hands",
            Self::Feet => "feet",
            Self::Accessory1 => "accessory_1",
            Self::Accessory2 => "accessory_2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ItemCategory {
    Weapon,
    Armor,
    Consumable,
    Quest,
    #[default]
    Misc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ItemRarity {
    #[default]
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InventoryMode {
    #[default]
    Slots,
    Weight,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum FlagValue {
    Bool(bool),
    Number(i64),
    String(String),
}

impl FlagValue {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<i64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_string(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlagType {
    Bool,
    Number,
    String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CampaignMode {
    #[default]
    Combat,
    Narrative,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodexEntry {
    pub title: String,
    #[serde(default = "default_codex_category")]
    pub category: String,
    #[serde(default)]
    pub summary: String,
}

fn default_codex_category() -> String {
    "Lore".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub title: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default = "default_genre")]
    pub genre: String,
    #[serde(default = "default_accent")]
    pub accent_color: String,
    pub start_scene: String,
    #[serde(default)]
    pub mode: CampaignMode,
    #[serde(default = "default_hp_label")]
    pub hp_label: String,
    #[serde(default = "default_currency_label")]
    pub currency_label: String,
    #[serde(default)]
    pub slot_labels: BTreeMap<EquipmentSlot, String>,
    #[serde(default)]
    pub inventory_mode: InventoryMode,
    #[serde(default = "default_capacity")]
    pub inventory_capacity: u32,
    #[serde(default)]
    pub starting_gold: i64,
    #[serde(default = "default_target_turns")]
    pub target_turns: u32,
    #[serde(default)]
    pub synopsis: String,
}

fn default_hp_label() -> String {
    "HP".to_string()
}

fn default_currency_label() -> String {
    "g".to_string()
}

fn default_target_turns() -> u32 {
    100
}

fn default_version() -> String {
    "1.0.0".to_string()
}
fn default_lang() -> String {
    "en".to_string()
}
fn default_genre() -> String {
    "Dark Fantasy".to_string()
}
fn default_accent() -> String {
    "#D4AF37".to_string()
}
fn default_capacity() -> u32 {
    20
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub portrait_prompt: String,
    #[serde(default)]
    pub stats: StatBlock,
    #[serde(default = "default_hp")]
    pub max_hp: i32,
    #[serde(default)]
    pub starting_equipment: BTreeMap<EquipmentSlot, String>,
    #[serde(default)]
    pub starting_inventory: BTreeMap<String, u32>,
    #[serde(default)]
    pub starting_flags: BTreeMap<String, FlagValue>,
    #[serde(default)]
    pub bio: String,
}

fn default_hp() -> i32 {
    20
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub portrait_prompt: String,
    #[serde(default = "default_disposition")]
    pub initial_disposition: String,
    #[serde(default)]
    pub voice: String,
    #[serde(default)]
    pub bio: String,
}

fn default_disposition() -> String {
    "Neutral".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: ItemCategory,
    #[serde(default)]
    pub slot: Option<EquipmentSlot>,
    #[serde(default)]
    pub rarity: ItemRarity,
    #[serde(default = "default_weight")]
    pub weight: u32,
    #[serde(default)]
    pub stackable: bool,
    #[serde(default)]
    pub damage_dice: Option<String>,
    #[serde(default)]
    pub attack_stat: Option<StatKind>,
    #[serde(default)]
    pub ac_bonus: i32,
    #[serde(default)]
    pub bonuses: BTreeMap<StatKind, i32>,
    #[serde(default)]
    pub value: i64,
    #[serde(default)]
    pub heal_dice: Option<String>,
    #[serde(default)]
    pub image_prompt: String,
    #[serde(default)]
    pub description: String,
}

fn default_weight() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlagDef {
    pub id: String,
    pub flag_type: FlagType,
    pub default: FlagValue,
    #[serde(default)]
    pub visible_in_journal: bool,
    #[serde(default)]
    pub journal_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckDef {
    pub stat: StatKind,
    pub dc: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum EffectOp {
    SetFlag { id: String, value: String },
    AddItem { id: String, count: u32 },
    RemoveItem { id: String, count: u32 },
    AddGold { amount: i64 },
    AddHp { amount: i32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChoiceDef {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub condition: Option<String>,
    #[serde(default)]
    pub check: Option<CheckDef>,
    #[serde(default)]
    pub effects: Vec<EffectOp>,
    #[serde(default)]
    pub on_success: Vec<EffectOp>,
    #[serde(default)]
    pub on_failure: Vec<EffectOp>,
    #[serde(default)]
    pub next_scene: Option<String>,
    #[serde(default)]
    pub success_scene: Option<String>,
    #[serde(default)]
    pub failure_scene: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatEnemyDef {
    pub name: String,
    pub max_hp: i32,
    pub ac: i32,
    #[serde(default)]
    pub attack_bonus: i32,
    #[serde(default = "default_enemy_dmg")]
    pub damage_dice: String,
    #[serde(default)]
    pub flee_dc: i32,
    #[serde(default)]
    pub gold_reward: i64,
    #[serde(default)]
    pub loot: BTreeMap<String, u32>,
    pub victory_scene: String,
    pub defeat_scene: String,
    #[serde(default)]
    pub flee_scene: Option<String>,
}

fn default_enemy_dmg() -> String {
    "1d6".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneDef {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub chapter: String,
    #[serde(default)]
    pub image_prompt: String,
    #[serde(default)]
    pub on_enter: Vec<EffectOp>,
    #[serde(default)]
    pub gm_notes: String,
    #[serde(default)]
    pub narration: String,
    #[serde(default)]
    pub choices: Vec<ChoiceDef>,
    #[serde(default)]
    pub combat: Option<CombatEnemyDef>,
    #[serde(default)]
    pub is_ending: bool,
    #[serde(default)]
    pub ending_tier: Option<String>,
    #[serde(default)]
    pub ending_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoryModule {
    pub manifest: Manifest,
    pub world_lore: String,
    pub backgrounds: Vec<BackgroundDef>,
    pub npcs: BTreeMap<String, NpcDef>,
    pub items: BTreeMap<String, ItemDef>,
    pub flags: BTreeMap<String, FlagDef>,
    pub scenes: BTreeMap<String, SceneDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub file: String,
    pub context: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterState {
    pub name: String,
    pub background_id: String,
    pub background_name: String,
    pub portrait_prompt: String,
    pub base_stats: StatBlock,
    pub hp: i32,
    pub max_hp: i32,
    pub gold: i64,
    #[serde(default = "default_level")]
    pub level: u32,
    #[serde(default)]
    pub xp: u32,
    #[serde(default)]
    pub unspent_stat_points: u32,
}

fn default_level() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryEntry {
    pub item_id: String,
    pub quantity: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatState {
    pub enemy_name: String,
    pub enemy_hp: i32,
    pub enemy_max_hp: i32,
    pub enemy_ac: i32,
    pub enemy_attack_bonus: i32,
    pub enemy_damage_dice: String,
    pub flee_dc: i32,
    pub gold_reward: i64,
    pub loot: BTreeMap<String, u32>,
    pub victory_scene: String,
    pub defeat_scene: String,
    pub flee_scene: Option<String>,
    pub round: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcDialogueLine {
    pub speaker: String,
    pub line: String,
    #[serde(default)]
    pub emotion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnLogEntry {
    pub id: String,
    pub turn_number: u32,
    pub scene_id: String,
    pub player_action: String,
    pub narration: String,
    #[serde(default)]
    pub npc_dialogue: Vec<NpcDialogueLine>,
    #[serde(default)]
    pub dice_rolls: Vec<DiceRollResult>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSummary {
    pub id: String,
    pub module_id: String,
    pub slot_name: String,
    pub character_name: String,
    pub current_scene_id: String,
    pub hp: i32,
    pub max_hp: i32,
    pub gold: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleSummary {
    pub id: String,
    pub title: String,
    pub version: String,
    pub author: String,
    pub genre: String,
    pub accent_color: String,
    pub synopsis: String,
    pub path: String,
    pub save_count: u32,
    pub imported_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StoryArcPhase {
    #[default]
    Setup,
    RisingAction,
    Climax,
    Finale,
}

impl StoryArcPhase {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Setup => "Setup",
            Self::RisingAction => "Rising Action",
            Self::Climax => "Climax",
            Self::Finale => "Finale",
        }
    }

    pub fn from_progress(turn_number: u32, target_turns: u32) -> Self {
        let target = target_turns.max(4) as f32;
        let ratio = (turn_number as f32) / target;
        if ratio < 0.25 {
            Self::Setup
        } else if ratio < 0.60 {
            Self::RisingAction
        } else if ratio < 0.90 {
            Self::Climax
        } else {
            Self::Finale
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DynamicChoice {
    pub id: String,
    pub label: String,
    #[serde(default = "default_choice_kind")]
    pub kind: String,
    #[serde(default)]
    pub check_stat: Option<StatKind>,
    #[serde(default)]
    pub check_dc: Option<i32>,
    #[serde(default)]
    pub is_ending: bool,
    #[serde(default)]
    pub ending_tier: Option<String>,
    #[serde(default)]
    pub ending_hint: Option<String>,
}

fn default_choice_kind() -> String {
    "narrative".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndingSummary {
    #[serde(default)]
    pub ending_id: Option<String>,
    pub title: String,
    #[serde(default = "default_outcome")]
    pub outcome: String,
    #[serde(default)]
    pub epilogue: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockedEndingRecord {
    pub id: String,
    pub title: String,
    #[serde(default = "default_outcome")]
    pub outcome: String,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub epilogue: String,
    pub unlocked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleProgress {
    pub module_id: String,
    #[serde(default)]
    pub unlocked_endings: Vec<UnlockedEndingRecord>,
    #[serde(default)]
    pub visited_scenes: Vec<String>,
    #[serde(default)]
    pub seen_flags: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub discovered_codex: Vec<CodexEntry>,
    #[serde(default)]
    pub total_endings: u32,
    #[serde(default)]
    pub total_scenes: u32,
    #[serde(default)]
    pub completion_percent: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowchartNode {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub chapter: String,
    #[serde(default)]
    pub is_ending: bool,
    #[serde(default)]
    pub ending_tier: Option<String>,
    #[serde(default)]
    pub ending_hint: Option<String>,
    #[serde(default)]
    pub visited: bool,
    #[serde(default)]
    pub unlocked: bool,
    #[serde(default)]
    pub has_snapshot: bool,
    #[serde(default)]
    pub flags_touched: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowchartEdge {
    pub from_scene: String,
    pub to_scene: String,
    pub choice_label: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub condition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowchartData {
    pub nodes: Vec<FlowchartNode>,
    pub edges: Vec<FlowchartEdge>,
    pub progress: ModuleProgress,
}

fn default_outcome() -> String {
    "victory".to_string()
}

/// Snapshot returned to UI after every deterministic Rust state change.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameStateSnapshot {
    pub save_id: String,
    pub slot_name: String,
    pub module_id: String,
    pub module_title: String,
    pub accent_color: String,
    #[serde(default)]
    pub mode: CampaignMode,
    #[serde(default = "default_hp_label")]
    pub hp_label: String,
    #[serde(default = "default_currency_label")]
    pub currency_label: String,
    #[serde(default)]
    pub slot_labels: BTreeMap<EquipmentSlot, String>,
    pub character: CharacterState,
    pub effective_stats: StatBlock,
    pub equip_bonuses: BTreeMap<StatKind, i32>,
    pub ac: i32,
    pub inventory: Vec<InventoryEntry>,
    pub inventory_used: u32,
    pub inventory_capacity: u32,
    pub inventory_mode: InventoryMode,
    pub equipment: BTreeMap<EquipmentSlot, String>,
    pub flags: BTreeMap<String, FlagValue>,
    pub current_scene: SceneDef,
    pub available_choices: Vec<ResolvedChoice>,
    pub dynamic_choices: Vec<DynamicChoice>,
    pub arc_phase: StoryArcPhase,
    pub turn_number: u32,
    pub target_turns: u32,
    pub ending_reached: Option<EndingSummary>,
    #[serde(default)]
    pub has_checkpoint: bool,
    #[serde(default)]
    pub hero_points: u32,
    #[serde(default)]
    pub pinned_memories: Vec<String>,
    #[serde(default)]
    pub story_summary: String,
    #[serde(default)]
    pub reputation_tags: Vec<String>,
    #[serde(default)]
    pub codex: Vec<CodexEntry>,
    #[serde(default)]
    pub shop_open: bool,
    #[serde(default)]
    pub can_undo: bool,
    #[serde(default = "default_day_number")]
    pub day_number: u32,
    #[serde(default = "default_time_of_day")]
    pub time_of_day: String,
    #[serde(default = "default_next_level_xp")]
    pub next_level_xp: u32,
    #[serde(default)]
    pub leveled_up_to: Option<u32>,
    pub active_combat: Option<CombatState>,
    pub last_dice_rolls: Vec<DiceRollResult>,
    pub recent_logs: Vec<TurnLogEntry>,
    pub hidden_flag_count: u32,
    pub visible_flags: Vec<VisibleFlagState>,
    pub offline_mode: bool,
}

fn default_day_number() -> u32 {
    1
}

fn default_time_of_day() -> String {
    "Morning".to_string()
}

fn default_next_level_xp() -> u32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedChoice {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub check_stat: Option<StatKind>,
    pub check_dc: Option<i32>,
    pub has_condition: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisibleFlagState {
    pub id: String,
    pub label: String,
    pub flag_type: FlagType,
    pub value: FlagValue,
}

/// Mirrors SAPA (`MimicMessenger`) `SafetyThreshold` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SafetyThreshold {
    BlockLowAndAbove,
    BlockMediumAndAbove,
    #[default]
    BlockOnlyHigh,
    BlockNone,
}

impl SafetyThreshold {
    pub fn gemini_value(&self) -> &'static str {
        match self {
            SafetyThreshold::BlockLowAndAbove => "BLOCK_LOW_AND_ABOVE",
            SafetyThreshold::BlockMediumAndAbove => "BLOCK_MEDIUM_AND_ABOVE",
            SafetyThreshold::BlockOnlyHigh => "BLOCK_ONLY_HIGH",
            SafetyThreshold::BlockNone => "BLOCK_NONE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LlmProvider {
    #[default]
    Gemini,
    OpenAiCompatible,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub llm_provider: LlmProvider,
    pub gemini_api_key: String,
    pub gemini_model: String,
    pub openai_base_url: String,
    pub openai_api_key: String,
    pub openai_model: String,
    pub safety_threshold: SafetyThreshold,
    pub cloudflare_account_id: String,
    pub cloudflare_api_token: String,
    pub cloudflare_model: String,
    pub auto_generate_art: bool,
    pub offline_mode_default: bool,
    pub narrative_font_size: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            llm_provider: LlmProvider::Gemini,
            gemini_api_key: String::new(),
            gemini_model: "gemini-2.5-flash".to_string(),
            openai_base_url: "https://openrouter.ai/api/v1".to_string(),
            openai_api_key: String::new(),
            openai_model: "google/gemini-2.5-flash".to_string(),
            safety_threshold: SafetyThreshold::BlockOnlyHigh,
            cloudflare_account_id: String::new(),
            cloudflare_api_token: String::new(),
            cloudflare_model: "@cf/black-forest-labs/flux-2-klein-9b".to_string(),
            auto_generate_art: false,
            offline_mode_default: false,
            narrative_font_size: "medium".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposedCheck {
    pub stat: StatKind,
    pub dc: i32,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposedEffect {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub value: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiGmResponse {
    pub narration: String,
    #[serde(default)]
    pub npc_dialogue: Vec<NpcDialogueLine>,
    #[serde(default)]
    pub choices: Vec<DynamicChoice>,
    #[serde(default)]
    pub ending: Option<EndingSummary>,
    #[serde(default)]
    pub proposed_check: Option<ProposedCheck>,
    #[serde(default)]
    pub proposed_effects: Vec<ProposedEffect>,
    #[serde(default)]
    pub next_scene_id: Option<String>,
    #[serde(default)]
    pub shop_open: bool,
    #[serde(default)]
    pub reputation_tag: Option<String>,
    #[serde(default)]
    pub codex_entry: Option<CodexEntry>,
    #[serde(default)]
    pub story_summary_update: Option<String>,
}
