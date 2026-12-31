import { invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  EquipmentSlot,
  FlowchartData,
  GameStateSnapshot,
  ImportResult,
  ModelOption,
  ModuleProgress,
  ModuleSummary,
  SaveSummary,
  StoryModule,
} from "./types";

export const api = {
  listModules: () => invoke<ModuleSummary[]>("list_modules"),
  getModule: (moduleId: string) => invoke<StoryModule>("get_module", { moduleId }),
  importZipBase64: (dataBase64: string) =>
    invoke<ImportResult>("import_zip_base64", { dataBase64 }),
  importZipModule: (path: string) => invoke<ImportResult>("import_zip_module", { path }),
  listSaves: (moduleId: string) => invoke<SaveSummary[]>("list_saves", { moduleId }),
  startNewGame: (
    moduleId: string,
    backgroundId: string,
    characterName: string,
    slotName: string,
  ) =>
    invoke<GameStateSnapshot>("start_new_game", {
      moduleId,
      backgroundId,
      characterName,
      slotName,
    }),
  loadGame: (saveId: string) => invoke<GameStateSnapshot>("load_game", { saveId }),
  deleteSave: (saveId: string) => invoke<void>("delete_save", { saveId }),
  chooseOption: (saveId: string, choiceId: string) =>
    invoke<GameStateSnapshot>("choose_option", { saveId, choiceId }),
  submitFreeText: (saveId: string, actionText: string) =>
    invoke<GameStateSnapshot>("submit_free_text", { saveId, actionText }),
  combatAction: (saveId: string, action: "attack" | "flee" | "use_item", itemId?: string) =>
    invoke<GameStateSnapshot>("combat_action", { saveId, action, itemId: itemId ?? null }),
  equipItem: (saveId: string, itemId: string) =>
    invoke<GameStateSnapshot>("equip_item", { saveId, itemId }),
  unequipSlot: (saveId: string, slot: EquipmentSlot) =>
    invoke<GameStateSnapshot>("unequip_slot", { saveId, slot }),
  useItem: (saveId: string, itemId: string) =>
    invoke<GameStateSnapshot>("use_item", { saveId, itemId }),
  dismissEnding: (saveId: string) =>
    invoke<GameStateSnapshot>("dismiss_ending", { saveId }),
  reloadCheckpoint: (saveId: string) =>
    invoke<GameStateSnapshot>("reload_checkpoint", { saveId }),
  togglePinMemory: (saveId: string, text: string) =>
    invoke<GameStateSnapshot>("toggle_pin_memory", { saveId, text }),
  spendHeroPointReroll: (
    saveId: string,
    statLabel: string,
    statMod: number,
    equipBonus: number,
    targetDc: number,
  ) =>
    invoke<GameStateSnapshot>("spend_hero_point_reroll", {
      saveId,
      statLabel,
      statMod,
      equipBonus,
      targetDc,
    }),
  buyItem: (saveId: string, itemId: string) =>
    invoke<GameStateSnapshot>("buy_item", { saveId, itemId }),
  sellItem: (saveId: string, itemId: string) =>
    invoke<GameStateSnapshot>("sell_item", { saveId, itemId }),
  undoLastTurn: (saveId: string) =>
    invoke<GameStateSnapshot>("undo_last_turn", { saveId }),
  spendStatPoint: (saveId: string, stat: string) =>
    invoke<GameStateSnapshot>("spend_stat_point", { saveId, stat }),
  forkSave: (sourceSaveId: string, newSlotName: string) =>
    invoke<string>("fork_save", { sourceSaveId, newSlotName }),
  getModuleProgress: (moduleId: string) =>
    invoke<ModuleProgress>("get_module_progress", { moduleId }),
  getModuleFlowchart: (moduleId: string) =>
    invoke<FlowchartData>("get_module_flowchart", { moduleId }),
  forkFromBranch: (moduleId: string, sceneId: string, newSlotName: string) =>
    invoke<GameStateSnapshot>("fork_from_branch", { moduleId, sceneId, newSlotName }),
  surviveWithPrice: (saveId: string) =>
    invoke<GameStateSnapshot>("survive_with_price", { saveId }),
  setOfflineMode: (saveId: string, offline: boolean) =>
    invoke<GameStateSnapshot>("set_offline_mode", { saveId, offline }),
  getConfig: () => invoke<AppConfig>("get_config"),
  saveConfig: (config: AppConfig) => invoke<void>("save_config", { config }),
  listAvailableModels: (config: AppConfig) =>
    invoke<ModelOption[]>("list_available_models", { config }),
  testLlmConnection: () => invoke<string>("test_llm_connection"),
  resolveModuleAsset: (moduleId: string, relStem: string) =>
    invoke<string | null>("resolve_module_asset", { moduleId, relStem }),
  generateSceneArt: (moduleId: string, prompt: string) =>
    invoke<string>("generate_scene_art", { moduleId, prompt }),
  getImageCacheSize: () => invoke<number>("get_image_cache_size"),
  clearImageCache: () => invoke<void>("clear_image_cache"),
};
