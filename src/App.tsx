import React, { useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  ArrowLeft,
  Backpack,
  BookOpen,
  Check,
  Coins,
  Copy,
  Dices,
  GitFork,
  Lock,
  Pin,
  Plus,
  RotateCcw,
  ScrollText,
  Send,
  Settings,
  Shield,
  ShoppingBag,
  Sparkles,
  Swords,
  Trash2,
  User,
  X,
} from "lucide-react";
import { api } from "./api";
import { fx } from "./fx";
import { GEMINI_PROMPT_1, GEMINI_PROMPT_2, ZIP_CHECKLIST_TREE } from "./prompts";
import {
  statMod,
  type AppConfig,
  type DiceRollResult,
  type EquipmentSlot,
  type FlowchartData,
  type GameStateSnapshot,
  type ItemCategory,
  type ModelOption,
  type ModuleProgress,
  type ModuleSummary,
  type SafetyThreshold,
  type SaveSummary,
  type StatKind,
  type StoryModule,
} from "./types";

type Screen = "library" | "setup" | "play" | "character" | "journal" | "settings";

const SLOT_LABELS: { key: EquipmentSlot; label: string }[] = [
  { key: "head", label: "Head" },
  { key: "body", label: "Body" },
  { key: "main_hand", label: "Main Hand" },
  { key: "off_hand", label: "Off Hand" },
  { key: "hands", label: "Hands" },
  { key: "feet", label: "Feet" },
  { key: "accessory_1", label: "Ring 1" },
  { key: "accessory_2", label: "Ring 2" },
];

const RARITY_BORDER: Record<string, string> = {
  common: "border-[#9B8F7E]/50",
  uncommon: "border-[#6EE7B7]/60",
  rare: "border-[#7192C9]/70",
  epic: "border-[#C084FC]/70",
  legendary: "border-[#F2C36B]",
};

export default function App() {
  const [screen, setScreen] = useState<Screen>("library");
  const [modules, setModules] = useState<ModuleSummary[]>([]);
  const [activeModule, setActiveModule] = useState<StoryModule | null>(null);
  const [saves, setSaves] = useState<SaveSummary[]>([]);
  const [snap, setSnap] = useState<GameStateSnapshot | null>(null);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [showGuide, setShowGuide] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [sceneArtUrl, setSceneArtUrl] = useState<string | null>(null);
  const [diceModal, setDiceModal] = useState<DiceRollResult | null>(null);
  const [showShop, setShowShop] = useState(false);
  const [cacheBytes, setCacheBytes] = useState(0);
  const [aiError, setAiError] = useState<string | null>(null);
  const [lastRetry, setLastRetry] = useState<(() => Promise<void>) | null>(null);
  const [flash, setFlash] = useState<"gold" | "crimson" | null>(null);

  const notify = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3200);
  };

  const refreshLibrary = async () => {
    try {
      const list = await api.listModules();
      setModules(list);
    } catch (e) {
      notify(String(e));
    }
  };

  useEffect(() => {
    refreshLibrary();
    api.getConfig().then(setConfig).catch(() => {});
  }, []);

  useEffect(() => {
    if (snap?.accent_color) {
      document.documentElement.style.setProperty("--module-accent", snap.accent_color);
    }
  }, [snap?.accent_color]);

  // Auto-resolve pre-bundled scene artwork from module assets/ when scene changes.
  useEffect(() => {
    if (!snap) return;
    let cancelled = false;
    setSceneArtUrl(null);
    api
      .resolveModuleAsset(snap.module_id, `scenes/${snap.current_scene.id}`)
      .then((path) => {
        if (!cancelled && path) {
          setSceneArtUrl(convertFileSrc(path));
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [snap?.module_id, snap?.current_scene.id]);

  const openModuleSetup = async (moduleId: string) => {
    try {
      const [mod, modSaves] = await Promise.all([api.getModule(moduleId), api.listSaves(moduleId)]);
      setActiveModule(mod);
      setSaves(modSaves);
      setScreen("setup");
    } catch (e) {
      notify(String(e));
    }
  };

  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const handleImportZip = () => {
    fileInputRef.current?.click();
  };

  const handleZipFileSelected = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    setBusy(true);
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      // Chunked base64 conversion to avoid call-stack limits on large ZIPs.
      const chunkSize = 0x8000;
      let binary = "";
      for (let i = 0; i < buf.length; i += chunkSize) {
        binary += String.fromCharCode(...buf.subarray(i, i + chunkSize));
      }
      const b64 = btoa(binary);
      const res = await api.importZipBase64(b64);
      await refreshLibrary();
      if (res.issues.length > 0) {
        notify(`Imported "${res.title}" with ${res.issues.length} warning(s).`);
        if (res.gemini_fix_prompt) {
          await navigator.clipboard?.writeText(res.gemini_fix_prompt);
        }
      } else {
        notify(`Imported "${res.title}" cleanly!`);
      }
    } catch (err) {
      notify(`Import failed: ${err}`);
    } finally {
      setBusy(false);
    }
  };

  const applySnapshot = (next: GameStateSnapshot, showRoll = false) => {
    const prevLevel = snap?.character.level;
    setSnap(next);
    if (prevLevel && next.character.level > prevLevel) {
      fx.crit();
      setFlash("gold");
      setTimeout(() => setFlash(null), 600);
      notify(`LEVEL UP! Lv. ${next.character.level} (+4 max ${next.hp_label}, +1 Stat Point)`);
    }
    if (showRoll && next.last_dice_rolls.length > 0) {
      const r = next.last_dice_rolls[0];
      setDiceModal(r);
      if (r.is_nat_20) {
        fx.crit();
        setFlash("gold");
        setTimeout(() => setFlash(null), 500);
      } else if (r.success === true) {
        fx.success();
      } else if (r.partial_success) {
        fx.partial();
      } else if (r.success === false) {
        fx.fail();
        setFlash("crimson");
        setTimeout(() => setFlash(null), 450);
      }
    }
  };

  const openSettings = async () => {
    try {
      const [cfg, bytes] = await Promise.all([api.getConfig(), api.getImageCacheSize()]);
      setConfig(cfg);
      setCacheBytes(bytes);
      setScreen("settings");
    } catch (e) {
      notify(String(e));
    }
  };

  return (
    <div
      className={`min-h-screen w-full max-w-[430px] mx-auto bg-[#16130D] text-[#EAE1D7] flex flex-col relative shadow-2xl border-x border-[#4E4637]/30 transition-shadow duration-300 ${
        flash === "gold"
          ? "ring-2 ring-inset ring-[#F2C36B]"
          : flash === "crimson"
            ? "ring-2 ring-inset ring-[#FFB4AB]"
            : ""
      }`}
    >
      <input
        ref={fileInputRef}
        type="file"
        accept=".zip,application/zip"
        onChange={handleZipFileSelected}
        className="hidden"
      />
      {/* Main Content */}
      <div className="flex-1 flex flex-col overflow-hidden">
        {screen === "library" && (
          <LibraryView
            modules={modules}
            busy={busy}
            onOpenGuide={() => setShowGuide(true)}
            onOpenSettings={openSettings}
            onSelectModule={openModuleSetup}
            onImportZip={handleImportZip}
          />
        )}

        {screen === "setup" && activeModule && (
          <CharacterSetupView
            module={activeModule}
            saves={saves}
            busy={busy}
            onBack={() => setScreen("library")}
            onStart={async (bgId, name) => {
              setBusy(true);
              try {
                const s = await api.startNewGame(
                  activeModule.manifest.id,
                  bgId,
                  name,
                  `${name || "Hero"} — Save`,
                );
                setSceneArtUrl(null);
                applySnapshot(s);
                setScreen("play");
              } catch (e) {
                notify(String(e));
              } finally {
                setBusy(false);
              }
            }}
            onLoadSave={async (saveId) => {
              setBusy(true);
              try {
                const s = await api.loadGame(saveId);
                setSceneArtUrl(null);
                applySnapshot(s);
                setScreen("play");
              } catch (e) {
                notify(String(e));
              } finally {
                setBusy(false);
              }
            }}
            onDeleteSave={async (saveId) => {
              await api.deleteSave(saveId);
              setSaves(await api.listSaves(activeModule.manifest.id));
            }}
            onForkSave={async (s) => {
              await api.forkSave(s.id, `${s.character_name} — Fork`);
              setSaves(await api.listSaves(activeModule.manifest.id));
              notify(`Forked save "${s.character_name}".`);
            }}
            onJumpBranch={async (sceneId, sceneTitle) => {
              setBusy(true);
              try {
                const s = await api.forkFromBranch(
                  activeModule.manifest.id,
                  sceneId,
                  `Branch: ${sceneTitle}`,
                );
                setSceneArtUrl(null);
                applySnapshot(s);
                setScreen("play");
                notify(`Jumped to "${sceneTitle}" in a new save slot.`);
              } catch (e) {
                notify(String(e));
              } finally {
                setBusy(false);
              }
            }}
          />
        )}

        {screen === "play" && snap && (
          <PlayView
            snap={snap}
            module={activeModule}
            busy={busy}
            sceneArtUrl={sceneArtUrl}
            aiError={aiError}
            onBack={() => setScreen("library")}
            onOpenSettings={openSettings}
            onDismissError={() => setAiError(null)}
            onRetry={lastRetry ? () => void lastRetry() : undefined}
            onGenerateArt={async () => {
              setBusy(true);
              try {
                const path = await api.generateSceneArt(
                  snap.module_id,
                  snap.current_scene.image_prompt || snap.current_scene.title,
                );
                setSceneArtUrl(convertFileSrc(path));
              } catch (e) {
                notify(String(e));
              } finally {
                setBusy(false);
              }
            }}
            onChoose={async (choiceId) => {
              const run = async () => {
                setBusy(true);
                setAiError(null);
                try {
                  const s = await api.chooseOption(snap.save_id, choiceId);
                  setLastRetry(null);
                  applySnapshot(s, true);
                } catch (e) {
                  setAiError(String(e));
                  setLastRetry(() => run);
                } finally {
                  setBusy(false);
                }
              };
              await run();
            }}
            onFreeText={async (text) => {
              const run = async () => {
                setBusy(true);
                setAiError(null);
                try {
                  const s = await api.submitFreeText(snap.save_id, text);
                  setLastRetry(null);
                  applySnapshot(s, true);
                } catch (e) {
                  setAiError(String(e));
                  setLastRetry(() => run);
                } finally {
                  setBusy(false);
                }
              };
              await run();
            }}
            onTogglePin={async (text) => {
              try {
                const s = await api.togglePinMemory(snap.save_id, text);
                setSnap(s);
                fx.pin();
                notify("Memory pin updated.");
              } catch (e) {
                notify(String(e));
              }
            }}
            onUndo={async () => {
              try {
                const s = await api.undoLastTurn(snap.save_id);
                setSnap(s);
                notify("Rewound 1 turn.");
              } catch (e) {
                notify(String(e));
              }
            }}
            onOpenShop={() => setShowShop(true)}
            onUseItem={async (itemId) => {
              try {
                applySnapshot(await api.useItem(snap.save_id, itemId), true);
                notify("Used item.");
              } catch (e) {
                notify(String(e));
              }
            }}
            onEquipItem={async (itemId) => {
              try {
                applySnapshot(await api.equipItem(snap.save_id, itemId));
                fx.success();
                notify("Equipped item.");
              } catch (e) {
                notify(String(e));
              }
            }}
            onCombatAction={async (action, itemId) => {
              setBusy(true);
              try {
                const s = await api.combatAction(snap.save_id, action, itemId);
                applySnapshot(s, true);
              } catch (e) {
                notify(String(e));
              } finally {
                setBusy(false);
              }
            }}
          />
        )}

        {screen === "character" && snap && activeModule && (
          <CharacterView
            snap={snap}
            module={activeModule}
            onEquip={async (itemId) => {
              try {
                applySnapshot(await api.equipItem(snap.save_id, itemId));
              } catch (e) {
                notify(String(e));
              }
            }}
            onUnequip={async (slot) => {
              try {
                applySnapshot(await api.unequipSlot(snap.save_id, slot));
              } catch (e) {
                notify(String(e));
              }
            }}
            onUseItem={async (itemId) => {
              try {
                applySnapshot(await api.useItem(snap.save_id, itemId), true);
              } catch (e) {
                notify(String(e));
              }
            }}
            onSpendStat={async (stat) => {
              try {
                applySnapshot(await api.spendStatPoint(snap.save_id, stat));
                fx.success();
              } catch (e) {
                notify(String(e));
              }
            }}
            onOpenShop={() => setShowShop(true)}
          />
        )}

        {screen === "journal" && snap && activeModule && (
          <JournalView
            snap={snap}
            module={activeModule}
            onJumpBranch={async (sceneId, sceneTitle) => {
              setBusy(true);
              try {
                const s = await api.forkFromBranch(
                  snap.module_id,
                  sceneId,
                  `Branch: ${sceneTitle}`,
                );
                setSceneArtUrl(null);
                applySnapshot(s);
                setScreen("play");
                notify(`Jumped to "${sceneTitle}" in a new save slot.`);
              } catch (e) {
                notify(String(e));
              } finally {
                setBusy(false);
              }
            }}
          />
        )}

        {screen === "settings" && config && (
          <SettingsView
            config={config}
            cacheBytes={cacheBytes}
            onBack={() => setScreen(snap ? "play" : "library")}
            onSave={async (nextCfg) => {
              await api.saveConfig(nextCfg);
              setConfig(nextCfg);
              notify("Settings saved.");
            }}
            onTestConnection={async (nextCfg) => {
              await api.saveConfig(nextCfg);
              setConfig(nextCfg);
              try {
                const res = await api.testLlmConnection();
                notify(res);
              } catch (e) {
                notify(`Test failed: ${e}`);
              }
            }}
            onClearCache={async () => {
              await api.clearImageCache();
              setCacheBytes(0);
              notify("Image cache cleared.");
            }}
          />
        )}
      </div>

      {/* Bottom Navigation Bar (shared on main tabs) */}
      {(screen === "library" || screen === "play" || screen === "character" || screen === "journal") && (
        <nav className="sticky bottom-0 z-20 bg-[#110E08]/95 backdrop-blur border-t border-[#4E4637]/60 px-2 py-2 flex justify-around">
          <NavBtn
            icon={<BookOpen className="w-5 h-5" />}
            label="Library"
            active={screen === "library"}
            onClick={() => setScreen("library")}
          />
          <NavBtn
            icon={<Swords className="w-5 h-5" />}
            label="Play"
            active={screen === "play"}
            disabled={!snap}
            onClick={() => snap && setScreen("play")}
          />
          <NavBtn
            icon={<User className="w-5 h-5" />}
            label="Character"
            active={screen === "character"}
            disabled={!snap}
            onClick={() => snap && setScreen("character")}
          />
          <NavBtn
            icon={<ScrollText className="w-5 h-5" />}
            label="Journal"
            active={screen === "journal"}
            disabled={!snap}
            onClick={() => snap && setScreen("journal")}
          />
        </nav>
      )}

      {/* Dice Roll Modal */}
      {diceModal && (
        <div
          className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-6"
          onClick={() => setDiceModal(null)}
        >
          <div
            className={`w-full max-w-sm rounded-xl bg-[#1F1B15] border-2 p-5 text-center ${
              diceModal.is_nat_20
                ? "border-[#F2C36B] shadow-[0_0_24px_rgba(242,195,107,0.35)]"
                : diceModal.is_nat_1
                  ? "border-[#FFB4AB]"
                  : "border-[#4E4637]"
            }`}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-center gap-2 text-[#F2C36B] mb-2">
              <Dices className="w-5 h-5" />
              <span className="text-xs font-bold uppercase tracking-wider">{diceModal.label}</span>
            </div>
            <div className="font-mono text-4xl font-bold tabular-nums text-[#EAE1D7] my-2">
              {diceModal.total}
            </div>
            <div className="font-mono text-xs text-[#D2C5B2] tabular-nums mb-3">
              {diceModal.expression} [{diceModal.rolls.join(", ")}]
              {diceModal.target_dc !== null ? ` vs DC ${diceModal.target_dc}` : ""}
            </div>
            {diceModal.is_nat_20 && (
              <div className="text-sm font-bold text-[#F2C36B] mb-3">NATURAL 20 — CRITICAL!</div>
            )}
            {diceModal.is_nat_1 && (
              <div className="text-sm font-bold text-[#FFB4AB] mb-3">NATURAL 1 — FUMBLE!</div>
            )}
            {!diceModal.is_nat_20 && !diceModal.is_nat_1 && diceModal.success !== null && (
              <div
                className={`text-sm font-bold mb-3 ${
                  diceModal.success
                    ? "text-[#6EE7B7]"
                    : diceModal.partial_success
                      ? "text-[#FBBF24]"
                      : "text-[#FFB4AB]"
                }`}
              >
                {diceModal.success
                  ? "Success"
                  : diceModal.partial_success
                    ? "Partial Success (Succeed at a Cost)"
                    : "Failed"}
              </div>
            )}
            {!diceModal.is_nat_20 &&
              !diceModal.success &&
              diceModal.target_dc !== null &&
              snap &&
              snap.can_undo &&
              snap.hero_points > 0 && (
                <button
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      const next = await api.spendHeroPointReroll(
                        snap.save_id,
                        diceModal.label,
                        diceModal.stat_modifier,
                        diceModal.equip_bonus,
                        diceModal.target_dc!,
                      );
                      applySnapshot(next, true);
                      notify("Fate rewritten with Advantage!");
                    } catch (e) {
                      notify(String(e));
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="w-full py-2 mb-2 rounded-lg bg-[#2E2923] border border-[#F2C36B] text-[#F2C36B] font-bold text-xs disabled:opacity-50"
                >
                  {busy
                    ? "Rerolling & rewriting fate..."
                    : `Reroll with Advantage (1 Hero Point · ${snap.hero_points} left)`}
                </button>
              )}
            <button
              disabled={busy}
              className="w-full py-2.5 rounded-lg bg-[#F2C36B] text-[#412D00] font-bold text-sm disabled:opacity-50"
              onClick={() => setDiceModal(null)}
            >
              Continue
            </button>
          </div>
        </div>
      )}

      {/* HP 0 Defeat / Recovery Modal */}
      {snap && snap.character.hp <= 0 && screen === "play" && (
        <div className="fixed inset-0 z-50 bg-black/85 flex items-center justify-center p-5">
          <div className="w-full max-w-sm rounded-2xl bg-[#1F1B15] border-2 border-[#FFB4AB]/70 p-5 space-y-4">
            <div className="text-center space-y-1">
              <div className="text-[11px] font-bold uppercase tracking-widest text-[#FFB4AB]">
                Defeated · 0 HP
              </div>
              <h2 className="font-serif text-xl font-bold text-[#EAE1D7]">
                You Have Fallen
              </h2>
              <p className="text-xs text-[#D2C5B2]">
                Your chronicle doesn&apos;t have to end here. Choose how to continue:
              </p>
            </div>
            <div className="space-y-2">
              {snap.has_checkpoint && (
                <button
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      applySnapshot(await api.reloadCheckpoint(snap.save_id));
                      notify("Restored from last checkpoint.");
                    } catch (e) {
                      notify(String(e));
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="w-full py-2.5 rounded-lg bg-[#F2C36B] text-[#412D00] font-bold text-sm"
                >
                  Reload Last Checkpoint
                </button>
              )}
              <button
                disabled={busy}
                onClick={async () => {
                  setBusy(true);
                  try {
                    applySnapshot(await api.surviveWithPrice(snap.save_id));
                    notify("Survived with 50% HP (-20% Gold).");
                  } catch (e) {
                    notify(String(e));
                  } finally {
                    setBusy(false);
                  }
                }}
                className="w-full py-2.5 rounded-lg bg-[#231F19] border border-[#FFB4AB]/60 text-[#FFDAD6] font-bold text-sm"
              >
                Survive with a Price (50% HP, -20% Gold)
              </button>
              <button
                onClick={() => setScreen("library")}
                className="w-full py-2 rounded-lg text-xs font-bold text-[#9B8F7E]"
              >
                Return to Library
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Epilogue / Ending Card Modal */}
      {snap?.ending_reached && screen === "play" && (
        <div className="fixed inset-0 z-50 bg-black/85 flex items-center justify-center p-5">
          <div className="w-full max-w-sm rounded-2xl bg-[#1F1B15] border-2 border-[#F2C36B] p-5 space-y-4 shadow-[0_0_32px_rgba(242,195,107,0.25)]">
            <div className="text-center space-y-1">
              <div className="text-[11px] font-bold uppercase tracking-widest text-[#F2C36B]">
                Chronicle Complete · {snap.ending_reached.outcome}
              </div>
              <h2 className="font-serif text-xl font-bold text-[#EAE1D7]">
                {snap.ending_reached.title}
              </h2>
            </div>
            {snap.ending_reached.epilogue && (
              <p className="font-serif text-xs leading-relaxed text-[#D2C5B2] max-h-40 overflow-y-auto">
                {snap.ending_reached.epilogue}
              </p>
            )}
            <div className="grid grid-cols-3 gap-2 text-center font-mono text-xs tabular-nums">
              <div className="rounded-lg bg-[#110E08] border border-[#4E4637]/60 p-2">
                <div className="text-[10px] text-[#9B8F7E]">Turns</div>
                <div className="font-bold text-[#EAE1D7]">{snap.turn_number}</div>
              </div>
              <div className="rounded-lg bg-[#110E08] border border-[#4E4637]/60 p-2">
                <div className="text-[10px] text-[#9B8F7E]">HP</div>
                <div className="font-bold text-[#6EE7B7]">
                  {snap.character.hp}/{snap.character.max_hp}
                </div>
              </div>
              <div className="rounded-lg bg-[#110E08] border border-[#4E4637]/60 p-2">
                <div className="text-[10px] text-[#9B8F7E]">Gold</div>
                <div className="font-bold text-[#F2C36B]">{snap.character.gold}g</div>
              </div>
            </div>
            <div className="space-y-2">
              <button
                onClick={() => setScreen("library")}
                className="w-full py-2.5 rounded-lg bg-[#F2C36B] text-[#412D00] font-bold text-sm"
              >
                Return to Library
              </button>
              <button
                onClick={async () => {
                  try {
                    applySnapshot(await api.dismissEnding(snap.save_id));
                  } catch (e) {
                    notify(String(e));
                  }
                }}
                className="w-full py-2 rounded-lg bg-[#231F19] border border-[#4E4637] text-[#DCC399] font-bold text-xs"
              >
                Keep Playing (Post-Game)
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Shop / Market Modal */}
      {showShop && snap && activeModule && (
        <div className="fixed inset-0 z-50 bg-black/80 flex items-end justify-center">
          <div className="w-full max-w-[430px] max-h-[82vh] overflow-y-auto rounded-t-2xl bg-[#1F1B15] border-t border-[#F2C36B]/60 p-4 space-y-3">
            <div className="flex items-center justify-between">
              <div>
                <h2 className="font-serif text-lg font-bold text-[#F2C36B]">
                  {snap.mode === "narrative" ? "Kafe & Toko" : "Shop / Market"}
                </h2>
                <p className="font-mono text-xs text-[#DCC399]">
                  Balance: {snap.character.gold}
                  {snap.currency_label}
                </p>
              </div>
              <button
                onClick={() => setShowShop(false)}
                className="p-2 rounded-full bg-[#2E2923] text-[#EAE1D7]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="space-y-1.5">
              <div className="text-[11px] font-bold uppercase tracking-wider text-[#9B8F7E]">
                Buy Items
              </div>
              {Object.values(activeModule.items)
                .filter((it) => it.value > 0)
                .map((it) => (
                  <div
                    key={it.id}
                    className="rounded-lg bg-[#110E08] border border-[#4E4637]/60 px-3 py-2 flex items-center justify-between gap-2"
                  >
                    <div className="min-w-0">
                      <div className="text-xs font-bold text-[#EAE1D7] truncate">{it.name}</div>
                      <div className="text-[10px] text-[#9B8F7E] capitalize">{it.category}</div>
                    </div>
                    <button
                      disabled={snap.character.gold < it.value}
                      onClick={async () => {
                        try {
                          applySnapshot(await api.buyItem(snap.save_id, it.id));
                          fx.success();
                          notify(`Bought ${it.name}.`);
                        } catch (e) {
                          notify(String(e));
                        }
                      }}
                      className="shrink-0 px-2.5 py-1 rounded bg-[#F2C36B] text-[#412D00] text-xs font-bold disabled:opacity-40"
                    >
                      {it.value}
                      {snap.currency_label}
                    </button>
                  </div>
                ))}
            </div>

            <div className="space-y-1.5 pt-1">
              <div className="text-[11px] font-bold uppercase tracking-wider text-[#9B8F7E]">
                Sell (50% Value)
              </div>
              {snap.inventory
                .map((e) => ({ e, d: activeModule.items[e.item_id] }))
                .filter((x) => x.d && x.d.category !== "quest")
                .map(({ e, d }, idx) => (
                  <div
                    key={`${e.item_id}-${idx}`}
                    className="rounded-lg bg-[#110E08] border border-[#4E4637]/60 px-3 py-2 flex items-center justify-between gap-2"
                  >
                    <div className="text-xs text-[#EAE1D7] truncate">
                      {d.name} {e.quantity > 1 ? `×${e.quantity}` : ""}
                    </div>
                    <button
                      onClick={async () => {
                        try {
                          applySnapshot(await api.sellItem(snap.save_id, d.id));
                          notify(`Sold ${d.name}.`);
                        } catch (err) {
                          notify(String(err));
                        }
                      }}
                      className="shrink-0 px-2.5 py-1 rounded bg-[#231F19] border border-[#6EE7B7]/50 text-[#6EE7B7] text-xs font-bold"
                    >
                      +{Math.max(1, Math.floor(d.value / 2))}
                      {snap.currency_label}
                    </button>
                  </div>
                ))}
            </div>
          </div>
        </div>
      )}

      {/* Gemini Guide Sheet Modal */}
      {showGuide && <GeminiGuideModal onClose={() => setShowGuide(false)} onCopy={notify} />}

      {/* Toast */}
      {toast && (
        <div className="fixed bottom-20 left-1/2 -translate-x-1/2 z-50 px-4 py-2 rounded-lg bg-[#2E2923] border border-[#F2C36B]/50 text-xs text-[#EAE1D7] shadow-lg max-w-[90%] text-center">
          {toast}
        </div>
      )}
    </div>
  );
}

function NavBtn({
  icon,
  label,
  active,
  disabled,
  onClick,
}: {
  icon: React.ReactNode;
  label: string;
  active: boolean;
  disabled?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      disabled={disabled}
      onClick={onClick}
      className={`flex flex-col items-center gap-1 px-3 py-1 rounded-lg text-xs font-bold transition ${
        active
          ? "text-[#F2C36B]"
          : disabled
            ? "text-[#9B8F7E]/40 cursor-not-allowed"
            : "text-[#D2C5B2] hover:text-[#F2C36B]"
      }`}
    >
      {icon}
      <span>{label}</span>
    </button>
  );
}

function LibraryView({
  modules,
  busy,
  onOpenGuide,
  onOpenSettings,
  onSelectModule,
  onImportZip,
}: {
  modules: ModuleSummary[];
  busy: boolean;
  onOpenGuide: () => void;
  onOpenSettings: () => void;
  onSelectModule: (id: string) => void;
  onImportZip: () => void;
}) {
  const [covers, setCovers] = useState<Record<string, string>>({});

  useEffect(() => {
    modules.forEach((m) => {
      api
        .resolveModuleAsset(m.id, "cover")
        .then((p) => {
          if (p) setCovers((prev) => ({ ...prev, [m.id]: convertFileSrc(p) }));
        })
        .catch(() => {});
    });
  }, [modules]);

  return (
    <div className="flex-1 overflow-y-auto p-4 pb-24 space-y-4">
      <header className="flex items-center justify-between gap-2">
        <h1 className="font-serif text-2xl font-bold text-[#F2C36B] tracking-tight">Virgo</h1>
        <div className="flex items-center gap-2 shrink-0">
          <button
            onClick={onOpenGuide}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#231F19] border border-[#4E4637] text-xs font-bold text-[#DCC399] hover:border-[#F2C36B]"
          >
            <Sparkles className="w-3.5 h-3.5 text-[#F2C36B]" />
            Gemini Guide
          </button>
          <button
            onClick={onOpenSettings}
            className="p-2 rounded-full bg-[#231F19] border border-[#4E4637] text-[#D2C5B2] hover:text-[#F2C36B]"
            aria-label="Settings"
          >
            <Settings className="w-4 h-4" />
          </button>
        </div>
      </header>

      {modules.length === 0 ? (
        <div className="rounded-xl bg-[#1F1B15] border border-[#4E4637]/70 p-6 text-center space-y-3">
          <p className="font-serif text-base text-[#EAE1D7]">No story packs imported yet.</p>
          <p className="text-xs text-[#9B8F7E]">
            Use the Gemini Guide to generate a modular .zip story pack, or import one from your
            device.
          </p>
        </div>
      ) : (
        <div className="space-y-3">
          {modules.map((m, idx) => (
            <div
              key={m.id}
              className={`rounded-xl overflow-hidden bg-[#1F1B15] border ${
                idx === 0 ? "border-[#F2C36B]/70" : "border-[#4E4637]/70"
              }`}
            >
              {covers[m.id] && (
                <img
                  src={covers[m.id]}
                  alt={m.title}
                  className="w-full h-36 object-cover border-b border-[#4E4637]/50"
                />
              )}
              <div className="p-4">
                <div className="flex items-center justify-between gap-2 mb-2">
                  <span
                    className="text-xs font-bold px-2.5 py-0.5 rounded-full"
                    style={{ backgroundColor: m.accent_color, color: "#0F0F0F" }}
                  >
                    {m.genre}
                  </span>
                  <span className="text-xs text-[#9B8F7E] tabular-nums">
                    {m.save_count} save{m.save_count === 1 ? "" : "s"}
                  </span>
                </div>
                <h2 className="font-serif text-lg font-bold text-[#EAE1D7] mb-1">{m.title}</h2>
                <p className="text-xs text-[#D2C5B2] line-clamp-2 mb-3">{m.synopsis}</p>
                <button
                  onClick={() => onSelectModule(m.id)}
                  className="w-full py-2.5 rounded-lg bg-[#F2C36B] text-[#412D00] font-bold text-sm hover:brightness-105"
                >
                  {m.save_count > 0 ? "Continue / Manage Saves" : "Start Chronicle"}
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      <button
        disabled={busy}
        onClick={onImportZip}
        className="w-full py-3 rounded-xl border border-dashed border-[#F2C36B]/70 bg-[#231F19] text-[#F2C36B] font-bold text-sm flex items-center justify-center gap-2 hover:bg-[#2E2923]"
      >
        <Plus className="w-4 h-4" />
        Import Story Pack (.zip)
      </button>
    </div>
  );
}

function CharacterSetupView({
  module,
  saves,
  busy,
  onBack,
  onStart,
  onLoadSave,
  onDeleteSave,
  onForkSave,
  onJumpBranch,
}: {
  module: StoryModule;
  saves: SaveSummary[];
  busy: boolean;
  onBack: () => void;
  onStart: (bgId: string, name: string) => void;
  onLoadSave: (saveId: string) => void;
  onDeleteSave: (saveId: string) => void;
  onForkSave: (save: SaveSummary) => void;
  onJumpBranch: (sceneId: string, sceneTitle: string) => void;
}) {
  const [tab, setTab] = useState<"new" | "saves" | "map">(saves.length > 0 ? "saves" : "new");
  const [selectedBg, setSelectedBg] = useState(module.backgrounds[0]?.id ?? "");
  const [charName, setCharName] = useState("Kaelen");
  const [portraitUrl, setPortraitUrl] = useState<string | null>(null);
  const bg = module.backgrounds.find((b) => b.id === selectedBg) ?? module.backgrounds[0];

  useEffect(() => {
    if (!bg) return;
    let cancelled = false;
    setPortraitUrl(null);
    api
      .resolveModuleAsset(module.manifest.id, `portraits/${bg.id}`)
      .then((p) => {
        if (!cancelled && p) setPortraitUrl(convertFileSrc(p));
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [module.manifest.id, bg?.id]);

  return (
    <div className="flex-1 overflow-y-auto p-4 space-y-4">
      <header className="flex items-center gap-3">
        <button
          onClick={onBack}
          className="p-2 rounded-lg bg-[#231F19] border border-[#4E4637] text-[#EAE1D7] shrink-0"
        >
          <ArrowLeft className="w-4 h-4" />
        </button>
        <h1 className="font-serif text-lg font-bold truncate flex-1">{module.manifest.title}</h1>
      </header>

      <div className="grid grid-cols-3 gap-1 p-1 rounded-lg bg-[#110E08] border border-[#4E4637]/60">
        <button
          onClick={() => setTab("new")}
          className={`py-2 rounded-md text-xs font-bold ${
            tab === "new" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
          }`}
        >
          New Chronicle
        </button>
        <button
          onClick={() => setTab("saves")}
          className={`py-2 rounded-md text-xs font-bold ${
            tab === "saves" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
          }`}
        >
          Saves ({saves.length})
        </button>
        <button
          onClick={() => setTab("map")}
          className={`py-2 rounded-md text-xs font-bold ${
            tab === "map" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
          }`}
        >
          Endings & Map
        </button>
      </div>

      {tab === "new" && bg && (
        <div className="space-y-4">
          <div className="flex gap-2 overflow-x-auto pb-1">
            {module.backgrounds.map((b) => (
              <button
                key={b.id}
                onClick={() => setSelectedBg(b.id)}
                className={`px-3.5 py-2 rounded-lg text-xs font-bold shrink-0 border ${
                  b.id === bg.id
                    ? "bg-[#2E2923] border-[#F2C36B] text-[#F2C36B]"
                    : "bg-[#1F1B15] border-[#4E4637] text-[#D2C5B2]"
                }`}
              >
                {b.name}
              </button>
            ))}
          </div>

          <div className="rounded-xl bg-[#1F1B15] border border-[#4E4637] p-4 space-y-3">
            <div className="flex items-center gap-3">
              {portraitUrl && (
                <img
                  src={portraitUrl}
                  alt={bg.name}
                  className="w-16 h-16 rounded-lg object-cover border border-[#F2C36B]/60 shrink-0"
                />
              )}
              <div className="flex-1 min-w-0">
                <h2 className="font-serif text-lg font-bold text-[#F2C36B] truncate">{bg.name}</h2>
                <span className="font-mono text-xs px-2 py-0.5 rounded bg-[#2E2923] text-[#EAE1D7]">
                  HP {bg.max_hp}
                </span>
              </div>
            </div>
            <p className="font-serif text-sm text-[#D2C5B2] leading-relaxed">{bg.bio}</p>

            <div className="grid grid-cols-3 gap-2">
              {(["STR", "DEX", "CON", "INT", "WIS", "CHA"] as StatKind[]).map((stat) => (
                <div
                  key={stat}
                  className="rounded-lg bg-[#110E08] border border-[#4E4637]/60 p-2 text-center"
                >
                  <div className="text-[11px] text-[#9B8F7E] font-bold">{stat}</div>
                  <div className="font-mono text-sm font-bold text-[#EAE1D7] tabular-nums">
                    {bg.stats[stat]}{" "}
                    <span className="text-[#F2C36B]">({statMod(bg.stats[stat])})</span>
                  </div>
                </div>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-bold text-[#D2C5B2]">Character Name</label>
            <input
              value={charName}
              onChange={(e) => setCharName(e.target.value)}
              className="w-full px-3 py-2.5 rounded-lg bg-[#110E08] border border-[#4E4637] text-sm text-[#EAE1D7] focus:border-[#F2C36B] outline-none"
              placeholder="Enter your hero's name"
            />
          </div>

          <button
            disabled={busy}
            onClick={() => onStart(bg.id, charName)}
            className="w-full py-3 rounded-lg bg-[#F2C36B] text-[#412D00] font-bold text-sm"
          >
            Begin Chronicle
          </button>
        </div>
      )}

      {tab === "saves" && (
        <div className="space-y-2.5">
          {saves.length === 0 ? (
            <p className="text-xs text-[#9B8F7E] text-center py-6">No save slots yet.</p>
          ) : (
            saves.map((s) => (
              <div
                key={s.id}
                className="rounded-xl bg-[#1F1B15] border border-[#4E4637] p-3 flex items-center justify-between gap-2"
              >
                <button className="flex-1 text-left min-w-0" onClick={() => onLoadSave(s.id)}>
                  <div className="font-bold text-sm text-[#EAE1D7] truncate">{s.character_name}</div>
                  <div className="font-mono text-xs text-[#9B8F7E] tabular-nums">
                    HP {s.hp}/{s.max_hp} · {s.gold}g · {s.current_scene_id}
                  </div>
                </button>
                <button
                  onClick={() => onForkSave(s)}
                  className="p-2 text-[#DCC399] hover:text-[#F2C36B]"
                  title="Fork Save (What If?)"
                >
                  <GitFork className="w-4 h-4" />
                </button>
                <button
                  onClick={() => onDeleteSave(s.id)}
                  className="p-2 text-[#9B8F7E] hover:text-[#FFB4AB]"
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              </div>
            ))
          )}
        </div>
      )}

      {tab === "map" && (
        <EndingsFlowchartPanel
          moduleId={module.manifest.id}
          onJumpBranch={onJumpBranch}
        />
      )}
    </div>
  );
}

function PlayView({
  snap,
  module,
  busy,
  sceneArtUrl,
  aiError,
  onBack,
  onOpenSettings,
  onDismissError,
  onRetry,
  onGenerateArt,
  onChoose,
  onFreeText,
  onTogglePin,
  onUndo,
  onOpenShop,
  onUseItem,
  onEquipItem,
  onCombatAction,
}: {
  snap: GameStateSnapshot;
  module: StoryModule | null;
  busy: boolean;
  sceneArtUrl: string | null;
  aiError: string | null;
  onBack: () => void;
  onOpenSettings: () => void;
  onDismissError: () => void;
  onRetry?: () => void;
  onGenerateArt: () => void;
  onChoose: (choiceId: string) => void;
  onFreeText: (text: string) => void;
  onTogglePin: (text: string) => void;
  onUndo: () => void;
  onOpenShop: () => void;
  onUseItem: (itemId: string) => void;
  onEquipItem: (itemId: string) => void;
  onCombatAction: (action: "attack" | "flee" | "use_item", itemId?: string) => void;
}) {
  const [freeText, setFreeText] = useState("");
  const [showBag, setShowBag] = useState(false);
  const [npcPortraits, setNpcPortraits] = useState<Record<string, string>>({});
  const hpPct = Math.max(0, Math.min(100, (snap.character.hp / Math.max(1, snap.character.max_hp)) * 100));

  useEffect(() => {
    if (!module) return;
    const emotions = ["neutral", "happy", "angry", "sad", "surprised", "blushing", "smug"];
    Object.values(module.npcs).forEach((npc) => {
      api
        .resolveModuleAsset(snap.module_id, `npcs/${npc.id}`)
        .then((p) => {
          if (p) setNpcPortraits((prev) => ({ ...prev, [npc.id]: convertFileSrc(p) }));
        })
        .catch(() => {});
      emotions.forEach((em) => {
        api
          .resolveModuleAsset(snap.module_id, `npcs/${npc.id}_${em}`)
          .then((p) => {
            if (p) setNpcPortraits((prev) => ({ ...prev, [`${npc.id}_${em}`]: convertFileSrc(p) }));
          })
          .catch(() => {});
      });
    });
  }, [snap.module_id, module]);

  const findNpcPortrait = (
    speaker: string,
    emotion?: string | null,
  ): { url: string | null; stockTag: string } => {
    const lower = speaker.toLowerCase();
    const em = emotion?.toLowerCase().trim();
    if (module) {
      const match = Object.values(module.npcs).find(
        (n) => lower.includes(n.name.toLowerCase()) || lower.includes(n.id.toLowerCase()),
      );
      if (match) {
        const exprUrl = em ? npcPortraits[`${match.id}_${em}`] : undefined;
        const neutralUrl = npcPortraits[`${match.id}_neutral`];
        const baseUrl = npcPortraits[match.id];
        if (exprUrl || neutralUrl || baseUrl) {
          return { url: exprUrl || neutralUrl || baseUrl, stockTag: "main" };
        }
      }
    }
    if (/guard|watch|soldier|halberd|knight|sentry/.test(lower)) {
      return { url: npcPortraits["stock_guard"] ?? null, stockTag: "GRD" };
    }
    if (/noble|lord|lady|duke|count|baron/.test(lower)) {
      return { url: npcPortraits["stock_noble"] ?? null, stockTag: "NBL" };
    }
    if (/citizen|crowd|villager|peasant|stranger|traveler|merchant|vendor/.test(lower)) {
      return { url: npcPortraits["stock_citizen"] ?? null, stockTag: "NPC" };
    }
    return { url: npcPortraits["stock_default"] ?? null, stockTag: speaker.charAt(0).toUpperCase() || "?" };
  };

  return (
    <div className="flex-1 flex flex-col overflow-hidden">
      {/* Aligned Sticky Header (Full Online AI GM) */}
      <header className="sticky top-0 z-20 bg-[#110E08]/95 backdrop-blur border-b border-[#4E4637]/60 px-3 py-2.5 space-y-2">
        <div className="flex items-center justify-between gap-2.5">
          <button
            onClick={onBack}
            className="shrink-0 whitespace-nowrap p-1.5 rounded-lg bg-[#231F19] border border-[#4E4637] text-[#EAE1D7]"
            aria-label="Back to Library"
          >
            <ArrowLeft className="w-4 h-4" />
          </button>
          <span className="min-w-0 flex-1 truncate font-serif text-sm font-bold text-[#EAE1D7]">
            {snap.current_scene.chapter || snap.current_scene.title}
          </span>
          {snap.can_undo && (
            <button
              disabled={busy}
              onClick={onUndo}
              className="shrink-0 p-1.5 rounded-lg bg-[#231F19] border border-[#4E4637] text-[#DCC399]"
              title="Undo Last Turn"
            >
              <RotateCcw className="w-3.5 h-3.5" />
            </button>
          )}
          <button
            onClick={() => setShowBag(true)}
            className="shrink-0 relative p-1.5 rounded-lg bg-[#231F19] border border-[#4E4637] text-[#DCC399]"
            title="Quick Bag (Use / Equip / Give in Story)"
          >
            <Backpack className="w-3.5 h-3.5" />
            {snap.inventory.length > 0 && (
              <span className="absolute -top-1 -right-1 text-[8px] font-mono font-bold px-1 rounded-full bg-[#F2C36B] text-[#412D00]">
                {snap.inventory.length}
              </span>
            )}
          </button>
          <button
            onClick={onOpenShop}
            className={`shrink-0 p-1.5 rounded-lg border ${
              snap.shop_open
                ? "bg-[#F2C36B]/20 border-[#F2C36B] text-[#F2C36B]"
                : "bg-[#231F19] border-[#4E4637] text-[#DCC399]"
            }`}
            title={snap.mode === "narrative" ? "Kafe & Toko" : "Shop"}
          >
            <ShoppingBag className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={onOpenSettings}
            className="shrink-0 whitespace-nowrap flex items-center gap-1 px-2.5 py-1 rounded-full text-xs font-bold border bg-[#2E2923] border-[#F2C36B]/70 text-[#F2C36B]"
          >
            <Sparkles className="w-3 h-3" />
            AI GM
          </button>
        </div>

        {/* Compact RPG HUD */}
        <div className="flex items-center gap-2 text-xs font-mono tabular-nums flex-wrap">
          <div className="flex-1 min-w-[110px] flex items-center gap-1.5">
            <span className="text-[#FFB4AB] font-bold">{snap.hp_label}</span>
            <div className="flex-1 h-2 rounded-full bg-[#2E2923] overflow-hidden">
              <div className="h-full bg-[#C85A32]" style={{ width: `${hpPct}%` }} />
            </div>
            <span>
              {snap.character.hp}/{snap.character.max_hp}
            </span>
          </div>
          <span className="flex items-center gap-1 text-[#AFCBFF]">
            <Shield className="w-3.5 h-3.5" /> {snap.ac}
          </span>
          <span className="flex items-center gap-1 text-[#F2C36B]">
            <Coins className="w-3.5 h-3.5" /> {snap.character.gold}
            {snap.currency_label}
          </span>
          <span
            className="px-1.5 py-0.5 rounded bg-[#231F19] border border-[#F2C36B]/40 text-[#F2C36B] text-[10px] font-bold shrink-0"
            title="Hero Points (Reroll failed checks with Advantage)"
          >
            ★ {snap.hero_points}
          </span>
          <span className="px-1.5 py-0.5 rounded bg-[#231F19] border border-[#4E4637]/60 text-[#DCC399] text-[10px] shrink-0">
            D{snap.day_number} · {snap.time_of_day}
          </span>
          <span
            className={`px-2 py-0.5 rounded-full text-[10px] font-bold uppercase tracking-wider shrink-0 ${
              snap.arc_phase === "finale"
                ? "bg-[#F2C36B]/25 text-[#F2C36B] border border-[#F2C36B]/50"
                : snap.arc_phase === "climax"
                  ? "bg-[#C85A32]/25 text-[#FFDAD6] border border-[#C85A32]/50"
                  : "bg-[#231F19] text-[#DCC399] border border-[#4E4637]/60"
            }`}
          >
            {snap.arc_phase.replace("_", " ")}
          </span>
        </div>
      </header>

      {/* Pinned Combat Enemy Bar */}
      {snap.active_combat && (
        <div className="bg-[#93000A]/30 border-b border-[#FFB4AB]/40 px-3 py-2 flex items-center justify-between gap-2 text-xs">
          <div className="font-bold text-[#FFDAD6] truncate">{snap.active_combat.enemy_name}</div>
          <div className="font-mono tabular-nums text-[#FFB4AB] shrink-0">
            HP {snap.active_combat.enemy_hp}/{snap.active_combat.enemy_max_hp} · AC{" "}
            {snap.active_combat.enemy_ac}
          </div>
        </div>
      )}

      {/* Scrollable Narrative Feed */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4">
        {/* Scene Art Banner */}
        <div className="rounded-xl overflow-hidden bg-[#1F1B15] border border-[#4E4637]/70 relative">
          {sceneArtUrl ? (
            <img src={sceneArtUrl} alt={snap.current_scene.title} className="w-full h-36 object-cover" />
          ) : (
            <div className="h-24 flex flex-col items-center justify-center bg-gradient-to-b from-[#231F19] to-[#110E08] px-4 text-center">
              <span className="font-serif text-sm font-bold text-[#F2C36B]">
                {snap.current_scene.title}
              </span>
              <span className="text-[11px] text-[#9B8F7E] mt-0.5">Scene artwork on demand</span>
            </div>
          )}
          <button
            disabled={busy}
            onClick={onGenerateArt}
            className="absolute bottom-2 right-2 flex items-center gap-1 px-2.5 py-1 rounded-full bg-[#110E08]/85 border border-[#F2C36B]/60 text-[11px] font-bold text-[#F2C36B]"
          >
            <Sparkles className="w-3 h-3" />
            Generate Art
          </button>
        </div>

        {/* Turn History */}
        {snap.recent_logs.slice(-4).map((log) => (
          <div key={log.id} className="space-y-2.5">
            {log.dice_rolls.map((r, i) => (
              <div
                key={i}
                className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full font-mono text-xs tabular-nums border ${
                  r.partial_success
                    ? "bg-[#451A03]/40 border-[#FBBF24]/50 text-[#FBBF24]"
                    : r.success === false
                      ? "bg-[#93000A]/25 border-[#FFB4AB]/50 text-[#FFB4AB]"
                      : "bg-[#052E16]/40 border-[#6EE7B7]/40 text-[#6EE7B7]"
                }`}
              >
                <Dices className="w-3.5 h-3.5" />
                {r.label}: {r.total}
                {r.target_dc !== null ? ` vs DC ${r.target_dc}` : ""}
                {r.success !== null
                  ? r.success
                    ? " — Success"
                    : r.partial_success
                      ? " — Partial"
                      : " — Failed"
                  : ""}
              </div>
            ))}
            {(() => {
              const renderBubble = (d: (typeof log.npc_dialogue)[number], key: string) => {
                const avatar = findNpcPortrait(d.speaker, d.emotion);
                return (
                  <div
                    key={key}
                    className="rounded-xl bg-[#231F19] border border-[#F2C36B]/35 border-l-2 border-l-[#F2C36B] px-3 py-2.5 flex items-start gap-2.5 shadow-sm"
                  >
                    {avatar.url ? (
                      <img
                        src={avatar.url}
                        alt={d.speaker}
                        className="w-10 h-10 rounded-full object-cover border border-[#F2C36B]/70 shrink-0"
                      />
                    ) : (
                      <div
                        className={`w-10 h-10 rounded-full bg-[#110E08] border flex items-center justify-center font-mono text-[10px] font-bold shrink-0 ${
                          avatar.stockTag === "GRD" ||
                          avatar.stockTag === "NBL" ||
                          avatar.stockTag === "NPC"
                            ? "border-[#9B8F7E]/50 text-[#9B8F7E]"
                            : "border-[#F2C36B]/50 text-[#F2C36B]"
                        }`}
                      >
                        {avatar.stockTag}
                      </div>
                    )}
                    <div className="min-w-0 flex-1 space-y-0.5">
                      <div className="flex items-center gap-2">
                        <span className="font-serif text-xs font-bold text-[#F2C36B]">{d.speaker}</span>
                        {d.emotion && d.emotion !== "neutral" && (
                          <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-[#110E08] text-[#DCC399] capitalize">
                            {d.emotion}
                          </span>
                        )}
                      </div>
                      <div className="font-serif text-[14.5px] leading-snug text-[#EAE1D7]">
                        "{d.line}"
                      </div>
                    </div>
                  </div>
                );
              };

              const hasMarkers = /\[\[DLG:\d+\]\]/.test(log.narration);
              const blocks: React.ReactNode[] = [];
              if (hasMarkers) {
                const used = new Set<number>();
                const parts = log.narration.split(/(\[\[DLG:\d+\]\])/g);
                parts.forEach((part, idx) => {
                  const m = part.match(/^\[\[DLG:(\d+)\]\]$/);
                  if (m) {
                    const di = Number(m[1]);
                    if (log.npc_dialogue[di]) {
                      used.add(di);
                      blocks.push(renderBubble(log.npc_dialogue[di], `dlg-${di}-${idx}`));
                    }
                  } else if (part.trim()) {
                    blocks.push(
                      <p
                        key={`nar-${idx}`}
                        className="font-serif text-[13.5px] leading-[1.68] italic text-[#D2C5B2] whitespace-pre-line"
                      >
                        {part.trim()}
                      </p>,
                    );
                  }
                });
                log.npc_dialogue.forEach((d, di) => {
                  if (!used.has(di)) {
                    blocks.push(renderBubble(d, `dlg-tail-${di}`));
                  }
                });
              } else {
                // Fallback for legacy turns without inline markers: interleave paragraphs and dialogue.
                const paras = log.narration.split(/\n+/).map((p) => p.trim()).filter(Boolean);
                const maxLen = Math.max(paras.length, log.npc_dialogue.length);
                for (let i = 0; i < maxLen; i++) {
                  if (paras[i]) {
                    blocks.push(
                      <p
                        key={`p-${i}`}
                        className="font-serif text-[13.5px] leading-[1.68] italic text-[#D2C5B2]"
                      >
                        {paras[i]}
                      </p>,
                    );
                  }
                  if (log.npc_dialogue[i]) {
                    blocks.push(renderBubble(log.npc_dialogue[i], `d-${i}`));
                  }
                }
              }

              const cleanSnippet = log.narration.replace(/\[\[DLG:\d+\]\]/g, "").trim();
              const isPinned = snap.pinned_memories.some((p) =>
                cleanSnippet.startsWith(p.slice(0, 40)),
              );
              return (
                <div className="space-y-2.5">
                  {blocks}
                  <button
                    onClick={() => onTogglePin(cleanSnippet)}
                    className={`inline-flex items-center gap-1 text-[10px] font-mono px-2 py-0.5 rounded border ${
                      isPinned
                        ? "bg-[#F2C36B]/20 border-[#F2C36B]/60 text-[#F2C36B]"
                        : "bg-[#110E08] border-[#4E4637]/60 text-[#9B8F7E]"
                    }`}
                  >
                    <Pin className="w-2.5 h-2.5" />
                    {isPinned ? "Pinned" : "Pin Memory"}
                  </button>
                </div>
              );
            })()}
          </div>
        ))}
      </div>

      {/* AI Error Banner (Full Online — no silent downgrade) */}
      {aiError && (
        <div className="bg-[#93000A]/35 border-b border-[#FFB4AB]/50 px-3 py-2 space-y-1.5 text-xs">
          <div className="flex items-start justify-between gap-2">
            <span className="text-[#FFDAD6] leading-snug">{aiError}</span>
            <button onClick={onDismissError} className="text-[#FFB4AB] shrink-0">
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
          <div className="flex gap-2">
            {onRetry && (
              <button
                disabled={busy}
                onClick={onRetry}
                className="px-2.5 py-1 rounded bg-[#F2C36B] text-[#412D00] font-bold"
              >
                Retry
              </button>
            )}
            <button
              onClick={onOpenSettings}
              className="px-2.5 py-1 rounded bg-[#231F19] border border-[#4E4637] text-[#EAE1D7] font-bold"
            >
              Open Settings
            </button>
          </div>
        </div>
      )}

      {/* Bottom Action Dock */}
      <div className="bg-[#110E08] border-t border-[#4E4637]/60 p-3 space-y-2">
        {snap.active_combat ? (
          <div className="grid grid-cols-3 gap-2">
            <button
              disabled={busy}
              onClick={() => onCombatAction("attack")}
              className="py-2.5 rounded-lg bg-[#F2C36B] text-[#412D00] font-bold text-xs"
            >
              Attack
            </button>
            <button
              disabled={busy || !snap.inventory.some((e) => e.item_id === "health_potion")}
              onClick={() => onCombatAction("use_item", "health_potion")}
              className="py-2.5 rounded-lg bg-[#231F19] border border-[#6EE7B7]/50 text-[#6EE7B7] font-bold text-xs disabled:opacity-40"
            >
              Use Potion
            </button>
            <button
              disabled={busy}
              onClick={() => onCombatAction("flee")}
              className="py-2.5 rounded-lg bg-[#231F19] border border-[#4E4637] text-[#D2C5B2] font-bold text-xs"
            >
              Flee
            </button>
          </div>
        ) : (
          <div className="space-y-1.5 max-h-[42vh] overflow-y-auto pr-0.5">
            {(snap.dynamic_choices.length > 0
              ? snap.dynamic_choices.map((c) => ({
                  id: c.id,
                  label: c.label,
                  enabled: true,
                  check_stat: c.check_stat,
                  check_dc: c.check_dc,
                  kind: c.kind,
                  is_ending: c.is_ending,
                }))
              : snap.available_choices.map((c) => ({
                  id: c.id,
                  label: c.label,
                  enabled: c.enabled,
                  check_stat: c.check_stat,
                  check_dc: c.check_dc,
                  kind: c.has_condition ? "special" : "narrative",
                  is_ending: false,
                }))
            ).map((c) => (
              <button
                key={c.id}
                disabled={busy || !c.enabled}
                onClick={() => onChoose(c.id)}
                className={`w-full text-left px-3 py-2.5 rounded-lg text-sm font-medium border flex items-start justify-between gap-2 transition ${
                  !c.enabled
                    ? "bg-[#1A1610] border-[#4E4637]/30 text-[#9B8F7E]/50 cursor-not-allowed"
                    : c.is_ending || c.kind === "ending"
                      ? "bg-[#F2C36B]/15 border-[#F2C36B] text-[#F2C36B]"
                      : c.kind === "combat"
                        ? "bg-[#93000A]/20 border-[#FFB4AB]/60 text-[#FFDAD6]"
                        : c.kind === "item"
                          ? "bg-[#052E16]/30 border-[#6EE7B7]/50 text-[#6EE7B7]"
                          : c.kind === "special"
                            ? "bg-[#231F19] border-[#F2C36B]/80 text-[#F2C36B]"
                            : "bg-[#231F19] border-[#4E4637] text-[#EAE1D7] hover:border-[#F2C36B]"
                }`}
              >
                <span className="min-w-0 flex-1 leading-snug break-words whitespace-normal">
                  {c.label}
                </span>
                <span className="shrink-0 flex items-center gap-1 mt-0.5">
                  {c.is_ending && (
                    <span className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-[#F2C36B] text-[#412D00] font-bold">
                      END
                    </span>
                  )}
                  {c.kind === "combat" && (
                    <span className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-[#93000A] text-[#FFDAD6] font-bold">
                      ATK
                    </span>
                  )}
                  {c.check_stat && c.check_dc !== null && (
                    <span className="font-mono text-[11px] px-1.5 py-0.5 rounded bg-[#110E08] text-[#DCC399]">
                      {c.check_stat} {c.check_dc}
                    </span>
                  )}
                </span>
              </button>
            ))}
          </div>
        )}

        {!snap.active_combat && (
          <div className="space-y-1.5 pt-1">
            <button
              disabled={busy}
              onClick={() =>
                onFreeText(
                  "Continue the story naturally from this moment. Advance the scene by one rich novel-style beat (3–5 paragraphs, 250–450 words) with sensory details, atmosphere, character reactions, and natural NPC dialogue, pausing only at the next meaningful choice or turning point.",
                )
              }
              className="w-full py-2 rounded-lg bg-[#2E2923] border border-[#F2C36B]/70 text-xs font-bold text-[#F2C36B] hover:brightness-110 disabled:opacity-40"
            >
              {busy ? "AI GM is writing..." : "Continue Story →"}
            </button>
            <form
              className="flex items-center gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                if (!freeText.trim()) return;
                onFreeText(freeText.trim());
                setFreeText("");
              }}
            >
              <input
                value={freeText}
                onChange={(e) => setFreeText(e.target.value)}
                placeholder="Describe your action (AI GM)..."
                className="flex-1 px-3 py-2 rounded-lg bg-[#1F1B15] border border-[#4E4637] text-xs text-[#EAE1D7] focus:border-[#F2C36B] outline-none"
              />
              <button
                type="submit"
                disabled={busy || !freeText.trim()}
                className="p-2 rounded-lg bg-[#F2C36B] text-[#412D00] disabled:opacity-40"
              >
                <Send className="w-4 h-4" />
              </button>
            </form>
          </div>
        )}
      </div>

      {/* Quick Bag Drawer (Use / Equip / Give in Story) */}
      {showBag && module && (
        <div
          className="fixed inset-0 z-50 bg-black/75 flex items-end justify-center"
          onClick={() => setShowBag(false)}
        >
          <div
            className="w-full max-w-[430px] max-h-[70vh] rounded-t-2xl bg-[#1F1B15] border-t-2 border-[#F2C36B]/70 p-4 flex flex-col gap-3"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <h2 className="font-serif text-base font-bold text-[#F2C36B] flex items-center gap-1.5">
                <Backpack className="w-4 h-4" /> Quick Bag ({snap.inventory.length})
              </h2>
              <button onClick={() => setShowBag(false)} className="text-[#9B8F7E]">
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="overflow-y-auto space-y-2 pr-0.5">
              {snap.inventory.length === 0 ? (
                <p className="text-xs text-[#9B8F7E] text-center py-6">
                  Inventory is empty. Explore or visit the Shop!
                </p>
              ) : (
                snap.inventory.map((entry) => {
                  const def = module.items[entry.item_id];
                  if (!def) return null;
                  const canEquip = !!def.slot;
                  const isConsumable = def.category === "consumable";
                  return (
                    <div
                      key={entry.item_id}
                      className="rounded-xl bg-[#231F19] border border-[#4E4637]/70 p-2.5 flex items-center justify-between gap-2"
                    >
                      <div className="min-w-0 flex-1">
                        <div className="text-xs font-bold text-[#EAE1D7] truncate">
                          {def.name} {entry.quantity > 1 ? `×${entry.quantity}` : ""}
                        </div>
                        <div className="text-[10px] text-[#9B8F7E] truncate">
                          {def.category}
                          {def.slot ? ` · ${snap.slot_labels?.[def.slot] || def.slot}` : ""}
                        </div>
                      </div>
                      <div className="shrink-0 flex items-center gap-1.5">
                        {isConsumable && (
                          <button
                            disabled={busy}
                            onClick={() => {
                              onUseItem(entry.item_id);
                              setShowBag(false);
                            }}
                            className="px-2 py-1 rounded bg-[#6EE7B7]/20 border border-[#6EE7B7]/60 text-[#6EE7B7] text-[10px] font-bold"
                          >
                            Use
                          </button>
                        )}
                        {canEquip && (
                          <button
                            disabled={busy}
                            onClick={() => {
                              onEquipItem(entry.item_id);
                              setShowBag(false);
                            }}
                            className="px-2 py-1 rounded bg-[#F2C36B]/20 border border-[#F2C36B]/60 text-[#F2C36B] text-[10px] font-bold"
                          >
                            Equip
                          </button>
                        )}
                        <button
                          disabled={busy}
                          onClick={() => {
                            setShowBag(false);
                            onFreeText(
                              `I use or give my "${def.name}" (${def.id}) in this exact moment.`,
                            );
                          }}
                          className="px-2 py-1 rounded bg-[#2E2923] border border-[#DCC399]/60 text-[#DCC399] text-[10px] font-bold"
                        >
                          In Story
                        </button>
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function CharacterView({
  snap,
  module,
  onEquip,
  onUnequip,
  onUseItem,
  onSpendStat,
  onOpenShop,
}: {
  snap: GameStateSnapshot;
  module: StoryModule;
  onEquip: (itemId: string) => void;
  onUnequip: (slot: EquipmentSlot) => void;
  onUseItem: (itemId: string) => void;
  onSpendStat: (stat: StatKind) => void;
  onOpenShop: () => void;
}) {
  const [tab, setTab] = useState<"equip" | "inv">("equip");
  const [catFilter, setCatFilter] = useState<"all" | ItemCategory>("all");
  const [portraitUrl, setPortraitUrl] = useState<string | null>(null);
  const [itemIcons, setItemIcons] = useState<Record<string, string>>({});

  useEffect(() => {
    let cancelled = false;
    api
      .resolveModuleAsset(snap.module_id, `portraits/${snap.character.background_id}`)
      .then((p) => {
        if (!cancelled && p) setPortraitUrl(convertFileSrc(p));
      })
      .catch(() => {});

    // Resolve unique art for rare/epic/legendary items & stock icons for common/uncommon.
    snap.inventory.forEach((entry) => {
      const def = module.items[entry.item_id];
      if (!def) return;
      const isUnique =
        def.rarity === "rare" || def.rarity === "epic" || def.rarity === "legendary";
      const stem = isUnique ? `items/${def.id}` : `items/stock_${def.category}`;
      api
        .resolveModuleAsset(snap.module_id, stem)
        .then((p) => {
          if (!cancelled && p) {
            setItemIcons((prev) => ({ ...prev, [def.id]: convertFileSrc(p) }));
          }
        })
        .catch(() => {});
    });

    return () => {
      cancelled = true;
    };
  }, [snap.module_id, snap.character.background_id, snap.inventory]);

  return (
    <div className="flex-1 overflow-y-auto p-4 space-y-4">
      <div className="flex items-center gap-3">
        {portraitUrl && (
          <img
            src={portraitUrl}
            alt={snap.character.name}
            className="w-14 h-14 rounded-lg object-cover border border-[#F2C36B]/70 shrink-0"
          />
        )}
        <div className="flex-1 min-w-0">
          <h1 className="font-serif text-xl font-bold text-[#F2C36B] truncate">
            {snap.character.name}
          </h1>
          <p className="text-xs text-[#9B8F7E]">{snap.character.background_name}</p>
        </div>
        <div className="font-mono text-xs text-right tabular-nums text-[#D2C5B2] shrink-0">
          <div>Lv.{snap.character.level} · AC {snap.ac}</div>
          <div className="text-[#F2C36B]">
            {snap.character.gold}
            {snap.currency_label}
          </div>
        </div>
      </div>

      {/* XP Progress Bar */}
      <div className="rounded-lg bg-[#110E08] border border-[#4E4637]/60 p-2.5 space-y-1.5">
        <div className="flex items-center justify-between text-[11px] font-mono">
          <span className="text-[#DCC399] font-bold">
            XP {snap.character.xp} / {snap.next_level_xp}
          </span>
          {snap.character.unspent_stat_points > 0 ? (
            <span className="text-[#F2C36B] font-bold">
              +{snap.character.unspent_stat_points} Stat Pt
            </span>
          ) : (
            <button
              onClick={onOpenShop}
              className="text-[#F2C36B] underline font-sans font-bold"
            >
              {snap.mode === "narrative" ? "Kafe & Toko" : "Shop"}
            </button>
          )}
        </div>
        <div className="h-1.5 rounded-full bg-[#2E2923] overflow-hidden">
          <div
            className="h-full bg-[#F2C36B]"
            style={{
              width: `${Math.min(100, (snap.character.xp / Math.max(1, snap.next_level_xp)) * 100)}%`,
            }}
          />
        </div>
      </div>

      <div className="grid grid-cols-2 gap-1 p-1 rounded-lg bg-[#110E08] border border-[#4E4637]/60">
        <button
          onClick={() => setTab("equip")}
          className={`py-2 rounded-md text-xs font-bold ${
            tab === "equip" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
          }`}
        >
          Equipment & Stats
        </button>
        <button
          onClick={() => setTab("inv")}
          className={`py-2 rounded-md text-xs font-bold ${
            tab === "inv" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
          }`}
        >
          Inventory ({snap.inventory_used}/{snap.inventory_capacity})
        </button>
      </div>

      {tab === "equip" ? (
        <div className="space-y-4">
          <div className="grid grid-cols-2 gap-2">
            {SLOT_LABELS.map(({ key, label }) => {
              const displayLabel = snap.slot_labels?.[key] || label;
              const itemId = snap.equipment[key];
              const item = itemId ? module.items[itemId] : undefined;
              return (
                <button
                  key={key}
                  onClick={() => itemId && onUnequip(key)}
                  className={`rounded-lg p-2.5 text-left bg-[#1F1B15] border ${
                    item ? RARITY_BORDER[item.rarity] : "border-[#4E4637]/40"
                  }`}
                >
                  <div className="text-[11px] uppercase tracking-wider text-[#9B8F7E] font-bold truncate">
                    {displayLabel}
                  </div>
                  <div className="text-xs font-bold text-[#EAE1D7] truncate mt-0.5">
                    {item ? item.name : "Empty"}
                  </div>
                </button>
              );
            })}
          </div>

          <div className="grid grid-cols-3 gap-2">
            {(["STR", "DEX", "CON", "INT", "WIS", "CHA"] as StatKind[]).map((stat) => {
              const bonus = snap.equip_bonuses[stat] ?? 0;
              return (
                <div
                  key={stat}
                  className="rounded-lg bg-[#110E08] border border-[#4E4637]/60 p-2.5 text-center"
                >
                  <div className="text-[11px] text-[#9B8F7E] font-bold">{stat}</div>
                  <div className="font-mono text-sm font-bold text-[#EAE1D7] tabular-nums">
                    {snap.effective_stats[stat]}{" "}
                    <span className="text-[#F2C36B]">({statMod(snap.effective_stats[stat])})</span>
                  </div>
                  {bonus > 0 && (
                    <div className="font-mono text-[10px] text-[#6EE7B7]">+{bonus} gear</div>
                  )}
                  {snap.character.unspent_stat_points > 0 && (
                    <button
                      onClick={() => onSpendStat(stat)}
                      className="mt-1 px-2 py-0.5 rounded bg-[#F2C36B] text-[#412D00] font-mono text-[10px] font-bold"
                    >
                      +1
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        </div>
      ) : (
        <div className="space-y-3">
          <div className="flex gap-1.5 overflow-x-auto pb-1">
            {(["all", "weapon", "armor", "consumable", "quest"] as const).map((cat) => (
              <button
                key={cat}
                onClick={() => setCatFilter(cat)}
                className={`px-2.5 py-1 rounded-full text-xs font-bold capitalize border shrink-0 ${
                  catFilter === cat
                    ? "bg-[#2E2923] border-[#F2C36B] text-[#F2C36B]"
                    : "bg-[#1F1B15] border-[#4E4637] text-[#9B8F7E]"
                }`}
              >
                {cat}
              </button>
            ))}
          </div>

          <div className="space-y-2">
            {snap.inventory
              .map((entry) => ({ entry, def: module.items[entry.item_id] }))
              .filter((x) => x.def && (catFilter === "all" || x.def.category === catFilter))
              .map(({ entry, def }, idx) => (
                <div
                  key={`${entry.item_id}-${idx}`}
                  className={`rounded-xl bg-[#1F1B15] border p-3 space-y-1.5 ${
                    RARITY_BORDER[def.rarity]
                  }`}
                >
                  <div className="flex items-start gap-2.5">
                    {itemIcons[def.id] ? (
                      <img
                        src={itemIcons[def.id]}
                        alt={def.name}
                        className={`w-11 h-11 rounded-lg object-cover border shrink-0 ${RARITY_BORDER[def.rarity]}`}
                      />
                    ) : (
                      <div
                        className={`w-11 h-11 rounded-lg bg-[#110E08] border flex items-center justify-center font-mono text-[10px] font-bold uppercase text-[#9B8F7E] shrink-0 ${RARITY_BORDER[def.rarity]}`}
                      >
                        {def.category.slice(0, 3)}
                      </div>
                    )}
                    <div className="min-w-0 flex-1 space-y-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-bold text-sm text-[#EAE1D7] truncate">
                          {def.name}
                          {entry.quantity > 1 ? ` ×${entry.quantity}` : ""}
                        </span>
                        <span className="text-[11px] capitalize text-[#9B8F7E] shrink-0">
                          {def.rarity}
                        </span>
                      </div>
                      <p className="text-xs text-[#D2C5B2]">{def.description}</p>
                    </div>
                  </div>
                  <div className="flex gap-2 pt-1">
                    {def.slot && (
                      <button
                        onClick={() => onEquip(def.id)}
                        className="px-3 py-1 rounded bg-[#F2C36B] text-[#412D00] text-xs font-bold"
                      >
                        Equip
                      </button>
                    )}
                    {def.category === "consumable" && (
                      <button
                        onClick={() => onUseItem(def.id)}
                        className="px-3 py-1 rounded bg-[#6EE7B7] text-[#052E16] text-xs font-bold"
                      >
                        Use
                      </button>
                    )}
                  </div>
                </div>
              ))}
          </div>
        </div>
      )}
    </div>
  );
}

function JournalView({
  snap,
  module,
  onJumpBranch,
}: {
  snap: GameStateSnapshot;
  module: StoryModule;
  onJumpBranch: (sceneId: string, sceneTitle: string) => void;
}) {
  const npcs = Object.values(module.npcs);
  const [npcPortraits, setNpcPortraits] = useState<Record<string, string>>({});
  const [genNpcId, setGenNpcId] = useState<string | null>(null);
  const [jTab, setJTab] = useState<"chronicle" | "map">("chronicle");

  useEffect(() => {
    npcs.forEach((n) => {
      api
        .resolveModuleAsset(snap.module_id, `npcs/${n.id}`)
        .then((p) => {
          if (p) setNpcPortraits((prev) => ({ ...prev, [n.id]: convertFileSrc(p) }));
        })
        .catch(() => {});
    });
  }, [snap.module_id]);

  return (
    <div className="flex-1 overflow-y-auto p-4 space-y-4">
      <div className="flex items-center justify-between">
        <h1 className="font-serif text-xl font-bold text-[#F2C36B]">Chronicle Journal</h1>
        <span className="text-xs px-2.5 py-0.5 rounded-full bg-[#2E2923] text-[#DCC399] font-bold">
          {snap.current_scene.chapter || "Active"}
        </span>
      </div>

      <div className="grid grid-cols-2 gap-1 p-1 rounded-lg bg-[#110E08] border border-[#4E4637]/60">
        <button
          onClick={() => setJTab("chronicle")}
          className={`py-1.5 rounded-md text-xs font-bold ${
            jTab === "chronicle" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
          }`}
        >
          Chronicle & Flags
        </button>
        <button
          onClick={() => setJTab("map")}
          className={`py-1.5 rounded-md text-xs font-bold ${
            jTab === "map" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
          }`}
        >
          Endings & Map
        </button>
      </div>

      {jTab === "map" ? (
        <EndingsFlowchartPanel
          moduleId={snap.module_id}
          onJumpBranch={onJumpBranch}
        />
      ) : (
        <>

      <section className="space-y-2">
        <h2 className="text-xs font-bold uppercase tracking-wider text-[#9B8F7E]">
          Previously On...
        </h2>
        <div className="rounded-lg bg-[#1F1B15] border border-[#4E4637]/70 p-3 text-xs font-serif leading-relaxed text-[#D2C5B2]">
          {snap.story_summary || "Your story has just begun. A recap will appear automatically every 15 turns."}
        </div>
      </section>

      {snap.reputation_tags.length > 0 && (
        <section className="space-y-2">
          <h2 className="text-xs font-bold uppercase tracking-wider text-[#9B8F7E]">
            Reputation Echoes
          </h2>
          <div className="flex flex-wrap gap-1.5">
            {snap.reputation_tags.map((tag) => (
              <span
                key={tag}
                className="px-2.5 py-0.5 rounded-full text-xs font-bold bg-[#2E2923] border border-[#F2C36B]/50 text-[#F2C36B]"
              >
                {tag}
              </span>
            ))}
          </div>
        </section>
      )}

      {snap.codex.length > 0 && (
        <section className="space-y-2">
          <h2 className="text-xs font-bold uppercase tracking-wider text-[#9B8F7E]">
            Codex & Clues ({snap.codex.length})
          </h2>
          {snap.codex.map((entry, idx) => (
            <div
              key={idx}
              className="rounded-lg bg-[#1F1B15] border border-[#4E4637]/60 p-2.5 space-y-0.5"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-bold text-[#F2C36B] truncate">{entry.title}</span>
                <span className="text-[10px] font-mono text-[#9B8F7E] shrink-0">
                  {entry.category}
                </span>
              </div>
              <p className="text-xs text-[#D2C5B2]">{entry.summary}</p>
            </div>
          ))}
        </section>
      )}

      <section className="space-y-2">
        <h2 className="text-xs font-bold uppercase tracking-wider text-[#9B8F7E]">
          Pinned Key Memories ({snap.pinned_memories.length}/6)
        </h2>
        {snap.pinned_memories.length === 0 ? (
          <p className="text-xs text-[#9B8F7E]">
            Pin important scenes in Play View so the AI GM never forgets promises or key events.
          </p>
        ) : (
          snap.pinned_memories.map((mem, idx) => (
            <div
              key={idx}
              className="rounded-lg bg-[#110E08] border border-[#F2C36B]/40 px-3 py-2 text-xs text-[#DCC399] line-clamp-2"
            >
              📌 {mem}
            </div>
          ))
        )}
      </section>

      <section className="space-y-2">
        <h2 className="text-xs font-bold uppercase tracking-wider text-[#9B8F7E]">
          Discovered Flags & Factions
        </h2>
        {snap.visible_flags.map((f) => (
          <div
            key={f.id}
            className="rounded-lg bg-[#1F1B15] border border-[#4E4637]/70 px-3 py-2.5 flex items-center justify-between"
          >
            <span className="text-sm text-[#EAE1D7]">{f.label}</span>
            <span className="font-mono text-xs font-bold text-[#F2C36B]">
              {String(f.value.value)}
            </span>
          </div>
        ))}
        {snap.hidden_flag_count > 0 && (
          <div className="rounded-lg bg-[#110E08] border border-dashed border-[#4E4637] px-3 py-2 flex items-center gap-2 text-xs text-[#9B8F7E]">
            <Lock className="w-3.5 h-3.5" />
            {snap.hidden_flag_count} Hidden Flag{snap.hidden_flag_count === 1 ? "" : "s"}{" "}
            Undiscovered
          </div>
        )}
      </section>

      {npcs.length > 0 && (
        <section className="space-y-2">
          <h2 className="text-xs font-bold uppercase tracking-wider text-[#9B8F7E]">
            Encountered NPCs
          </h2>
          <div className="flex gap-2.5 overflow-x-auto pb-1">
            {npcs.map((n) => (
              <div
                key={n.id}
                className="shrink-0 w-44 rounded-lg bg-[#1F1B15] border border-[#4E4637] p-2.5 space-y-2"
              >
                <div className="flex items-center gap-2">
                  {npcPortraits[n.id] ? (
                    <img
                      src={npcPortraits[n.id]}
                      alt={n.name}
                      className="w-10 h-10 rounded-full object-cover border border-[#F2C36B]/70 shrink-0"
                    />
                  ) : (
                    <div className="w-10 h-10 rounded-full bg-[#110E08] border border-[#F2C36B]/50 flex items-center justify-center font-serif text-sm font-bold text-[#F2C36B] shrink-0">
                      {n.name.charAt(0).toUpperCase()}
                    </div>
                  )}
                  <div className="min-w-0">
                    <div className="font-serif text-sm font-bold text-[#EAE1D7] truncate">
                      {n.name}
                    </div>
                    <div className="text-[11px] text-[#F2C36B]">{n.initial_disposition}</div>
                  </div>
                </div>
                {(() => {
                  const bondFlag = snap.visible_flags.find((f) => {
                    const id = f.id.toLowerCase();
                    return (
                      f.flag_type === "number" &&
                      (id.includes(`trust_${n.id}`) ||
                        id.includes(`bond_${n.id}`) ||
                        id.includes(n.id.toLowerCase()))
                    );
                  });
                  if (!bondFlag) return null;
                  const val = Number(bondFlag.value.value) || 0;
                  const pct = Math.max(0, Math.min(100, ((val + 2) / 10) * 100));
                  const tier =
                    val >= 6
                      ? "Devoted"
                      : val >= 4
                        ? "Close"
                        : val >= 2
                          ? "Ally"
                          : val >= 0
                            ? "Neutral"
                            : "Wary";
                  return (
                    <div className="space-y-1">
                      <div className="flex justify-between text-[10px] font-mono text-[#DCC399]">
                        <span>{tier}</span>
                        <span>{val >= 0 ? `+${val}` : val}</span>
                      </div>
                      <div className="h-1.5 rounded-full bg-[#110E08] overflow-hidden">
                        <div className="h-full bg-[#F2C36B]" style={{ width: `${pct}%` }} />
                      </div>
                    </div>
                  );
                })()}
                <div className="text-[11px] text-[#9B8F7E] truncate">{n.role}</div>
                {!npcPortraits[n.id] && (
                  <button
                    disabled={genNpcId === n.id}
                    onClick={async () => {
                      setGenNpcId(n.id);
                      try {
                        const path = await api.generateSceneArt(
                          snap.module_id,
                          `dark fantasy RPG character portrait of ${n.name}, ${n.role}, ${n.bio}, obsidian background, oil painting`,
                        );
                        setNpcPortraits((prev) => ({ ...prev, [n.id]: convertFileSrc(path) }));
                      } catch {
                        // Silently keep monogram fallback if Cloudflare credentials aren't set yet
                      } finally {
                        setGenNpcId(null);
                      }
                    }}
                    className="w-full py-1 rounded bg-[#231F19] border border-[#F2C36B]/50 text-[10px] font-bold text-[#F2C36B] flex items-center justify-center gap-1 disabled:opacity-40"
                  >
                    <Sparkles className="w-3 h-3" />
                    {genNpcId === n.id ? "Generating..." : "Generate Portrait"}
                  </button>
                )}
              </div>
            ))}
          </div>
        </section>
      )}

      <section className="space-y-2">
        <h2 className="text-xs font-bold uppercase tracking-wider text-[#9B8F7E]">Turn History</h2>
        {snap.recent_logs
          .slice()
          .reverse()
          .map((log) => (
            <div key={log.id} className="rounded-lg bg-[#1F1B15] border border-[#4E4637]/50 p-3">
              <div className="flex items-center justify-between text-[11px] text-[#9B8F7E] mb-1">
                <span className="font-bold text-[#DCC399]">Turn {log.turn_number}</span>
                <span>{log.player_action}</span>
              </div>
              <p className="text-xs text-[#D2C5B2] line-clamp-2">{log.narration}</p>
            </div>
          ))}
      </section>
        </>
      )}
    </div>
  );
}

function EndingsFlowchartPanel({
  moduleId,
  onJumpBranch,
}: {
  moduleId: string;
  onJumpBranch: (sceneId: string, sceneTitle: string) => void;
}) {
  const [data, setData] = useState<FlowchartData | null>(null);
  const [sub, setSub] = useState<"endings" | "tree">("endings");
  const [revealedHints, setRevealedHints] = useState<Record<string, boolean>>({});
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .getModuleFlowchart(moduleId)
      .then((d) => {
        if (!cancelled) setData(d);
      })
      .catch((e) => {
        if (!cancelled) setErr(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, [moduleId]);

  if (err) {
    return <p className="text-xs text-[#FFB4AB] py-4 text-center">{err}</p>;
  }
  if (!data) {
    return <p className="text-xs text-[#9B8F7E] py-6 text-center">Loading story map...</p>;
  }

  const prog: ModuleProgress = data.progress;
  const endingNodes = data.nodes.filter((n) => n.is_ending);
  const storyNodes = data.nodes.filter((n) => !n.is_ending);
  const unlockedMap = new Map(prog.unlocked_endings.map((e) => [e.id, e]));

  return (
    <div className="space-y-3">
      <div className="rounded-xl bg-[#1F1B15] border border-[#F2C36B]/40 p-3 space-y-2">
        <div className="flex items-center justify-between text-xs">
          <span className="font-bold text-[#F2C36B]">
            Completion: {prog.completion_percent}%
          </span>
          <span className="font-mono text-[#D2C5B2]">
            {prog.unlocked_endings.length}/{prog.total_endings || prog.unlocked_endings.length} Endings ·{" "}
            {prog.visited_scenes.length}/{prog.total_scenes} Scenes
          </span>
        </div>
        <div className="w-full h-2 rounded-full bg-[#110E08] overflow-hidden">
          <div
            className="h-full bg-[#F2C36B] transition-all"
            style={{ width: `${Math.min(100, prog.completion_percent)}%` }}
          />
        </div>
      </div>

      <div className="grid grid-cols-2 gap-1 p-1 rounded-lg bg-[#110E08] border border-[#4E4637]/60">
        <button
          onClick={() => setSub("endings")}
          className={`py-1.5 rounded text-xs font-bold ${
            sub === "endings" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
          }`}
        >
          Endings ({prog.unlocked_endings.length}/{endingNodes.length})
        </button>
        <button
          onClick={() => setSub("tree")}
          className={`py-1.5 rounded text-xs font-bold ${
            sub === "tree" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
          }`}
        >
          Flag Tree ({storyNodes.length})
        </button>
      </div>

      {sub === "endings" ? (
        <div className="space-y-2">
          {endingNodes.length === 0 ? (
            <p className="text-xs text-[#9B8F7E] text-center py-4">
              No blueprint endings declared. Reach the finale to unlock AI endings!
            </p>
          ) : (
            endingNodes.map((n) => {
              const rec = unlockedMap.get(n.id);
              const showHint = !!revealedHints[n.id];
              return (
                <div
                  key={n.id}
                  className={`rounded-xl p-3 border space-y-1.5 ${
                    n.unlocked
                      ? "bg-[#231F19] border-[#F2C36B]/80"
                      : "bg-[#1A1610] border-[#4E4637]/50"
                  }`}
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0 flex-1">
                      <div className={`text-sm font-serif font-bold ${n.unlocked ? "text-[#F2C36B]" : "text-[#9B8F7E]"}`}>
                        {n.unlocked ? `★ ${n.title}` : "🔒 ??? (Locked Ending)"}
                      </div>
                      <div className="text-[10px] font-mono text-[#9B8F7E]">
                        {n.ending_tier || n.chapter || "Ending"}
                      </div>
                    </div>
                    {!n.unlocked && n.ending_hint && (
                      <button
                        onClick={() =>
                          setRevealedHints((p) => ({ ...p, [n.id]: !p[n.id] }))
                        }
                        className="shrink-0 text-[10px] px-2 py-0.5 rounded bg-[#2E2923] border border-[#4E4637] text-[#DCC399]"
                      >
                        {showHint ? "Hide Hint" : "Show Hint"}
                      </button>
                    )}
                  </div>
                  {n.unlocked && rec?.epilogue && (
                    <p className="text-xs text-[#D2C5B2] line-clamp-3">{rec.epilogue}</p>
                  )}
                  {!n.unlocked && showHint && n.ending_hint && (
                    <p className="text-xs text-[#DCC399] italic">{n.ending_hint}</p>
                  )}
                </div>
              );
            })
          )}
        </div>
      ) : (
        <BranchFlowchartCanvas
          moduleId={moduleId}
          data={data}
          onJumpBranch={onJumpBranch}
        />
      )}
    </div>
  );
}

function BranchFlowchartCanvas({
  moduleId,
  data,
  onJumpBranch,
}: {
  moduleId: string;
  data: FlowchartData;
  onJumpBranch: (sceneId: string, sceneTitle: string) => void;
}) {
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [selectedId, setSelectedId] = useState<string | null>(null);

  const chapters = Array.from(
    new Set(data.nodes.map((n) => n.chapter || "Story")),
  );
  const [activeChapter, setActiveChapter] = useState<string>("ALL");

  const visibleNodes =
    activeChapter === "ALL"
      ? data.nodes
      : data.nodes.filter((n) => (n.chapter || "Story") === activeChapter);
  const visibleIds = new Set(visibleNodes.map((n) => n.id));
  const visibleEdges = data.edges.filter(
    (e) => visibleIds.has(e.from_scene) && visibleIds.has(e.to_scene),
  );

  // Resolve thumbnails for visited scenes only (lazy & lightweight).
  useEffect(() => {
    let cancelled = false;
    visibleNodes
      .filter((n) => n.visited && !thumbs[n.id])
      .slice(0, 24)
      .forEach((n) => {
        api
          .resolveModuleAsset(moduleId, `scenes/${n.id}`)
          .then((p) => {
            if (!cancelled && p) {
              setThumbs((prev) => ({ ...prev, [n.id]: convertFileSrc(p) }));
            }
          })
          .catch(() => {});
      });
    return () => {
      cancelled = true;
    };
  }, [moduleId, activeChapter, data.nodes.length]);

  // Deterministic BFS horizontal layout (columns = depth, rows = branch index).
  const nodeMap = new Map(visibleNodes.map((n) => [n.id, n]));
  const inDegree = new Map<string, number>();
  visibleNodes.forEach((n) => inDegree.set(n.id, 0));
  visibleEdges.forEach((e) => {
    if (e.from_scene !== e.to_scene) {
      inDegree.set(e.to_scene, (inDegree.get(e.to_scene) ?? 0) + 1);
    }
  });
  const roots = visibleNodes.filter((n) => (inDegree.get(n.id) ?? 0) === 0);
  const depth = new Map<string, number>();
  const queue: string[] = (roots.length > 0 ? roots : visibleNodes.slice(0, 1)).map((n) => n.id);
  queue.forEach((id) => depth.set(id, 0));
  let head = 0;
  while (head < queue.length) {
    const cur = queue[head++];
    const d = depth.get(cur) ?? 0;
    for (const e of visibleEdges) {
      if (e.from_scene === cur && !depth.has(e.to_scene)) {
        depth.set(e.to_scene, Math.min(d + 1, 14));
        queue.push(e.to_scene);
      }
    }
  }
  visibleNodes.forEach((n) => {
    if (!depth.has(n.id)) depth.set(n.id, 0);
  });

  const colGroups = new Map<number, typeof visibleNodes>();
  visibleNodes.forEach((n) => {
    const col = depth.get(n.id) ?? 0;
    const arr = colGroups.get(col) ?? [];
    arr.push(n);
    colGroups.set(col, arr);
  });

  const COL_W = 158;
  const ROW_H = 92;
  const PAD_X = 28;
  const PAD_Y = 44;
  const CARD_W = 108;
  const CARD_H = 62;
  const maxCol = Math.max(0, ...Array.from(colGroups.keys()));
  const maxRows = Math.max(
    2,
    ...Array.from(colGroups.values()).map((a) => a.length),
  );
  const canvasW = Math.max(360, PAD_X * 2 + (maxCol + 1) * COL_W);
  const canvasH = Math.max(300, PAD_Y * 2 + maxRows * ROW_H + 56);

  const pos = new Map<string, { x: number; y: number }>();
  colGroups.forEach((arr, col) => {
    const totalH = arr.length * ROW_H;
    const startY = PAD_Y + (maxRows * ROW_H - totalH) / 2 + ROW_H / 2;
    arr.forEach((n, idx) => {
      pos.set(n.id, {
        x: PAD_X + col * COL_W + CARD_W / 2,
        y: startY + idx * ROW_H,
      });
    });
  });

  const selectedNode = selectedId ? nodeMap.get(selectedId) : null;
  const pct = Math.min(100, data.progress.completion_percent);

  return (
    <div className="space-y-2.5">
      {/* Chapter Filter Pills */}
      <div className="flex gap-1.5 overflow-x-auto pb-1">
        <button
          onClick={() => setActiveChapter("ALL")}
          className={`shrink-0 px-2.5 py-1 rounded-full text-[10px] font-bold border ${
            activeChapter === "ALL"
              ? "bg-[#F2C36B] border-[#F2C36B] text-[#412D00]"
              : "bg-[#1F1B15] border-[#4E4637] text-[#DCC399]"
          }`}
        >
          All
        </button>
        {chapters.map((ch) => (
          <button
            key={ch}
            onClick={() => setActiveChapter(ch)}
            className={`shrink-0 px-2.5 py-1 rounded-full text-[10px] font-bold border max-w-[140px] truncate ${
              activeChapter === ch
                ? "bg-[#F2C36B] border-[#F2C36B] text-[#412D00]"
                : "bg-[#1F1B15] border-[#4E4637] text-[#DCC399]"
            }`}
          >
            {ch}
          </button>
        ))}
      </div>

      {/* 2D Horizontal Branching Flowchart Canvas (inspired by visual novel node maps) */}
      <div className="relative rounded-2xl border border-[#F2C36B]/40 overflow-hidden bg-gradient-to-br from-[#1B1712] via-[#231D15] to-[#120F0A]">
        {/* Watermark Chapter Label */}
        <div className="pointer-events-none absolute top-2.5 right-3.5 z-0 text-right opacity-20 select-none">
          <div className="text-[10px] font-mono tracking-[0.2em] uppercase text-[#F2C36B]">
            {activeChapter === "ALL" ? "CHRONICLE" : "CHAPTER"}
          </div>
          <div className="font-serif text-xl font-bold text-[#F2C36B] leading-none">
            {activeChapter === "ALL" ? "MAP" : activeChapter.replace(/^Bab\s*/i, "")}
          </div>
        </div>

        <div className="overflow-x-auto relative z-10 pb-14">
          <div className="relative" style={{ width: canvasW, height: canvasH }}>
            {/* Orthogonal SVG Connectors */}
            <svg
              width={canvasW}
              height={canvasH}
              className="absolute inset-0 pointer-events-none"
            >
              {visibleEdges.map((e, idx) => {
                const a = pos.get(e.from_scene);
                const b = pos.get(e.to_scene);
                if (!a || !b || e.from_scene === e.to_scene) return null;
                const x1 = a.x + CARD_W / 2 - 4;
                const y1 = a.y;
                const x2 = b.x - CARD_W / 2 + 4;
                const y2 = b.y;
                const mx = x1 + (x2 - x1) * 0.45;
                const fromVisited = !!nodeMap.get(e.from_scene)?.visited;
                const toVisited = !!nodeMap.get(e.to_scene)?.visited;
                const active = fromVisited && toVisited;
                return (
                  <g key={idx}>
                    <path
                      d={`M ${x1} ${y1} H ${mx} V ${y2} H ${x2}`}
                      fill="none"
                      stroke={active ? "#F2C36B" : "#9B8F7E"}
                      strokeWidth={active ? 3 : 1.5}
                      strokeOpacity={active ? 0.95 : 0.45}
                      strokeDasharray={active ? undefined : "6 5"}
                    />
                    {/* Diamond decision junction on branches */}
                    {Math.abs(y2 - y1) > 8 && (
                      <polygon
                        points={`${mx},${y2 - 6} ${mx + 6},${y2} ${mx},${y2 + 6} ${mx - 6},${y2}`}
                        fill={active ? "#F2C36B" : "#1F1B15"}
                        stroke={active ? "#412D00" : "#9B8F7E"}
                        strokeWidth={1.5}
                      />
                    )}
                  </g>
                );
              })}
            </svg>

            {/* Scene Thumbnail Cards & Locked Padlock Badges */}
            {visibleNodes.map((n) => {
              const p = pos.get(n.id);
              if (!p) return null;
              const thumb = thumbs[n.id];
              const isSelected = selectedId === n.id;
              return (
                <button
                  key={n.id}
                  onClick={() => setSelectedId(isSelected ? null : n.id)}
                  style={{
                    left: p.x - CARD_W / 2,
                    top: p.y - CARD_H / 2,
                    width: CARD_W,
                    height: CARD_H,
                  }}
                  className={`absolute rounded-lg overflow-hidden transition flex flex-col items-center justify-center ${
                    n.visited
                      ? `border-2 ${isSelected ? "border-[#FFF3C4] scale-105" : "border-[#F2C36B]"} bg-[#2A241C] shadow-lg`
                      : `border border-dashed ${isSelected ? "border-[#DCC399]" : "border-[#9B8F7E]/60"} bg-[#1A1610]/90`
                  }`}
                >
                  {n.visited ? (
                    <>
                      {thumb && (
                        <img
                          src={thumb}
                          alt={n.title}
                          className="absolute inset-0 w-full h-full object-cover opacity-80"
                        />
                      )}
                      <div className="absolute inset-0 bg-gradient-to-t from-black/80 via-black/25 to-transparent" />
                      <div className="relative z-10 w-6 h-6 rounded-full bg-black/55 border border-[#F2C36B] flex items-center justify-center text-[#F2C36B] text-[9px] font-bold">
                        {n.is_ending ? "★" : "▶"}
                      </div>
                      <span className="relative z-10 mt-0.5 px-1 text-[9px] font-bold text-[#FFF3C4] leading-tight line-clamp-1">
                        {n.title}
                      </span>
                    </>
                  ) : (
                    <div className="flex flex-col items-center gap-0.5 text-[#9B8F7E]">
                      <div className="w-7 h-7 rounded-md bg-[#2E2923] border border-[#4E4637] flex items-center justify-center">
                        <Lock className="w-3.5 h-3.5 text-[#DCC399]" />
                      </div>
                      <span className="text-[8px] font-mono uppercase tracking-wider">
                        {n.is_ending ? "Ending" : "Locked"}
                      </span>
                    </div>
                  )}
                </button>
              );
            })}
          </div>
        </div>

        {/* Bottom Milestone Progress Bar (25% · 50% · 75% · 100%) */}
        <div className="absolute bottom-2 left-2.5 right-2.5 z-20 rounded-xl bg-[#110E08]/92 border border-[#F2C36B]/40 px-3 py-2 backdrop-blur-sm">
          <div className="flex items-center justify-between text-[10px] mb-1">
            <span className="font-bold text-[#F2C36B]">Progress · {pct}%</span>
            <span className="px-1.5 py-0.5 rounded bg-[#F2C36B] text-[#412D00] font-bold text-[9px]">
              Current
            </span>
          </div>
          <div className="relative h-1.5 rounded-full bg-[#2E2923] overflow-hidden">
            <div
              className="h-full bg-gradient-to-r from-[#C96F5A] to-[#F2C36B] transition-all"
              style={{ width: `${pct}%` }}
            />
          </div>
          <div className="flex justify-between text-[9px] font-mono text-[#9B8F7E] mt-1">
            <span>25%</span>
            <span>50%</span>
            <span>75%</span>
            <span>100%</span>
          </div>
        </div>
      </div>

      {/* Selected Node Inspector & Jump/Fork Action */}
      {selectedNode && (
        <div className="rounded-xl bg-[#231F19] border border-[#F2C36B]/60 p-3 space-y-2">
          <div className="flex items-start justify-between gap-2">
            <div className="min-w-0 flex-1">
              <div className="text-xs font-serif font-bold text-[#F2C36B]">
                {selectedNode.visited
                  ? `${selectedNode.is_ending ? "★ " : ""}${selectedNode.title}`
                  : "🔒 Locked Node"}
              </div>
              <div className="text-[10px] font-mono text-[#9B8F7E]">
                {selectedNode.chapter || selectedNode.id}
              </div>
            </div>
            <button
              onClick={() => setSelectedId(null)}
              className="text-[#9B8F7E] shrink-0"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
          {selectedNode.visited ? (
            <>
              {selectedNode.flags_touched.length > 0 && (
                <div className="flex flex-wrap gap-1">
                  {selectedNode.flags_touched.map((fid) => (
                    <span
                      key={fid}
                      className="text-[9px] font-mono px-1.5 py-0.5 rounded bg-[#110E08] text-[#DCC399]"
                    >
                      ⚑ {fid}
                    </span>
                  ))}
                </div>
              )}
              {selectedNode.has_snapshot && (
                <button
                  onClick={() => onJumpBranch(selectedNode.id, selectedNode.title)}
                  className="w-full py-2 rounded-lg bg-[#F2C36B] text-[#412D00] text-xs font-bold flex items-center justify-center gap-1.5"
                >
                  <GitFork className="w-3.5 h-3.5" />
                  Jump & Fork Here
                </button>
              )}
            </>
          ) : (
            <p className="text-xs text-[#DCC399] italic">
              {selectedNode.ending_hint ||
                "Explore other choices or earlier branch points to unlock this scene."}
            </p>
          )}
        </div>
      )}
    </div>
  );
}

const DEFAULT_GEMINI_MODELS: ModelOption[] = [
  {
    id: "gemini-2.5-flash",
    label: "Gemini 2.5 Flash",
    description: "Best balance for RPG storytelling, long text & fast turns.",
    supports_vision: true,
    long_context: true,
    recommended: true,
  },
  {
    id: "gemini-2.5-pro",
    label: "Gemini 2.5 Pro",
    description: "Deep reasoning & richest prose for long campaigns (slower).",
    supports_vision: true,
    long_context: true,
    recommended: true,
  },
  {
    id: "gemini-2.5-flash-lite",
    label: "Gemini 2.5 Flash-Lite",
    description: "Ultra-fast & cheapest, good for quick short exchanges.",
    supports_vision: true,
    long_context: true,
    recommended: false,
  },
];

const DEFAULT_OPENAI_MODELS: ModelOption[] = [
  {
    id: "google/gemini-2.5-flash",
    label: "Google: Gemini 2.5 Flash",
    description: "Best balance for RPG storytelling, long text & fast turns.",
    supports_vision: true,
    long_context: true,
    recommended: true,
  },
  {
    id: "anthropic/claude-3.5-sonnet",
    label: "Anthropic: Claude 3.5 Sonnet",
    description: "Top-tier creative writing & nuanced NPC dialogue.",
    supports_vision: true,
    long_context: true,
    recommended: true,
  },
  {
    id: "deepseek/deepseek-chat",
    label: "DeepSeek Chat",
    description: "Strong low-cost roleplay model (text only).",
    supports_vision: false,
    long_context: true,
    recommended: true,
  },
];

function SettingsView({
  config,
  cacheBytes,
  onBack,
  onSave,
  onTestConnection,
  onClearCache,
}: {
  config: AppConfig;
  cacheBytes: number;
  onBack: () => void;
  onSave: (cfg: AppConfig) => void;
  onTestConnection: (cfg: AppConfig) => void;
  onClearCache: () => void;
}) {
  const [draft, setDraft] = useState<AppConfig>(config);
  const [models, setModels] = useState<ModelOption[]>(
    config.llm_provider === "gemini" ? DEFAULT_GEMINI_MODELS : DEFAULT_OPENAI_MODELS,
  );
  const [loadingModels, setLoadingModels] = useState(false);
  const [modelsMsg, setModelsMsg] = useState<string | null>(null);

  const activeModelId =
    draft.llm_provider === "gemini" ? draft.gemini_model : draft.openai_model;
  const activeModelMeta =
    models.find((m) => m.id === activeModelId) ?? models[0] ?? null;

  const fetchModels = async (cfg: AppConfig) => {
    setLoadingModels(true);
    setModelsMsg(null);
    try {
      const list = await api.listAvailableModels(cfg);
      if (list.length > 0) {
        setModels(list);
        setModelsMsg(`Loaded ${list.length} available models.`);
        const cur = cfg.llm_provider === "gemini" ? cfg.gemini_model : cfg.openai_model;
        if (!list.some((m) => m.id === cur)) {
          const pick = list[0].id;
          setDraft((prev) =>
            prev.llm_provider === "gemini"
              ? { ...prev, gemini_model: pick }
              : { ...prev, openai_model: pick },
          );
        }
      } else {
        setModelsMsg("No compatible models returned.");
      }
    } catch (e) {
      setModelsMsg(String(e));
    } finally {
      setLoadingModels(false);
    }
  };

  const safetyOptions: { value: SafetyThreshold; label: string }[] = [
    { value: "BlockMediumAndAbove", label: "Medium" },
    { value: "BlockOnlyHigh", label: "Relaxed" },
    { value: "BlockNone", label: "Off" },
  ];

  return (
    <div className="flex-1 overflow-y-auto p-4 space-y-4">
      <header className="flex items-center gap-3">
        <button
          onClick={onBack}
          className="p-2 rounded-lg bg-[#231F19] border border-[#4E4637] text-[#EAE1D7]"
        >
          <ArrowLeft className="w-4 h-4" />
        </button>
        <h1 className="font-serif text-xl font-bold text-[#F2C36B]">Settings</h1>
      </header>

      {/* Text AI Game Master (BYOK) */}
      <div className="rounded-xl bg-[#1F1B15] border border-[#4E4637] p-4 space-y-3">
        <h2 className="font-serif text-sm font-bold text-[#F2C36B]">Text AI Game Master (BYOK)</h2>
        <div className="grid grid-cols-2 gap-1 p-1 rounded-lg bg-[#110E08]">
          <button
            onClick={() => {
              const next = { ...draft, llm_provider: "gemini" as const };
              setDraft(next);
              setModels(DEFAULT_GEMINI_MODELS);
              setModelsMsg(null);
            }}
            className={`py-1.5 rounded text-xs font-bold ${
              draft.llm_provider === "gemini" ? "bg-[#2E2923] text-[#F2C36B]" : "text-[#9B8F7E]"
            }`}
          >
            Gemini API
          </button>
          <button
            onClick={() => {
              const next = { ...draft, llm_provider: "open_ai_compatible" as const };
              setDraft(next);
              setModels(DEFAULT_OPENAI_MODELS);
              setModelsMsg(null);
            }}
            className={`py-1.5 rounded text-xs font-bold ${
              draft.llm_provider === "open_ai_compatible"
                ? "bg-[#2E2923] text-[#F2C36B]"
                : "text-[#9B8F7E]"
            }`}
          >
            OpenAI-Compatible
          </button>
        </div>

        {draft.llm_provider === "gemini" ? (
          <div className="flex gap-2">
            <input
              type="password"
              value={draft.gemini_api_key}
              onChange={(e) => setDraft({ ...draft, gemini_api_key: e.target.value })}
              placeholder="Gemini API Key"
              className="flex-1 min-w-0 px-3 py-2 rounded-lg bg-[#110E08] border border-[#4E4637] text-xs"
            />
            <button
              disabled={loadingModels}
              onClick={() => fetchModels(draft)}
              className="shrink-0 px-3 py-2 rounded-lg bg-[#231F19] border border-[#F2C36B]/60 text-xs font-bold text-[#F2C36B] disabled:opacity-50"
            >
              {loadingModels ? "Loading..." : "Load Models"}
            </button>
          </div>
        ) : (
          <>
            <input
              value={draft.openai_base_url}
              onChange={(e) => setDraft({ ...draft, openai_base_url: e.target.value })}
              placeholder="https://openrouter.ai/api/v1"
              className="w-full px-3 py-2 rounded-lg bg-[#110E08] border border-[#4E4637] text-xs font-mono"
            />
            <div className="flex gap-2">
              <input
                type="password"
                value={draft.openai_api_key}
                onChange={(e) => setDraft({ ...draft, openai_api_key: e.target.value })}
                placeholder="API Key"
                className="flex-1 min-w-0 px-3 py-2 rounded-lg bg-[#110E08] border border-[#4E4637] text-xs"
              />
              <button
                disabled={loadingModels}
                onClick={() => fetchModels(draft)}
                className="shrink-0 px-3 py-2 rounded-lg bg-[#231F19] border border-[#F2C36B]/60 text-xs font-bold text-[#F2C36B] disabled:opacity-50"
              >
                {loadingModels ? "Loading..." : "Load Models"}
              </button>
            </div>
          </>
        )}

        {/* Model Dropdown + Capability Card */}
        <div className="space-y-1.5">
          <div className="text-xs font-bold text-[#D2C5B2]">AI Model</div>
          <select
            value={activeModelId}
            onChange={(e) => {
              const val = e.target.value;
              setDraft((prev) =>
                prev.llm_provider === "gemini"
                  ? { ...prev, gemini_model: val }
                  : { ...prev, openai_model: val },
              );
            }}
            className="w-full px-3 py-2.5 rounded-lg bg-[#110E08] border border-[#4E4637] text-xs text-[#EAE1D7] focus:border-[#F2C36B] outline-none"
          >
            {models.map((m) => (
              <option key={m.id} value={m.id} className="bg-[#110E08] text-[#EAE1D7]">
                {m.recommended ? `★ ${m.label}` : m.label}
              </option>
            ))}
          </select>

          {activeModelMeta && (
            <div className="rounded-lg bg-[#110E08] border border-[#4E4637]/70 p-2.5 space-y-1.5">
              <div className="flex flex-wrap gap-1.5">
                {activeModelMeta.recommended && (
                  <span className="text-[10px] font-bold px-2 py-0.5 rounded-full bg-[#F2C36B]/20 text-[#F2C36B] border border-[#F2C36B]/50">
                    ★ Recommended
                  </span>
                )}
                <span
                  className={`text-[10px] font-bold px-2 py-0.5 rounded-full border ${
                    activeModelMeta.supports_vision
                      ? "bg-[#6EE7B7]/15 text-[#6EE7B7] border-[#6EE7B7]/40"
                      : "bg-[#2E2923] text-[#9B8F7E] border-[#4E4637]"
                  }`}
                >
                  {activeModelMeta.supports_vision ? "Vision Supported" : "Text Only"}
                </span>
                {activeModelMeta.long_context && (
                  <span className="text-[10px] font-bold px-2 py-0.5 rounded-full bg-[#AFCBFF]/15 text-[#AFCBFF] border border-[#AFCBFF]/40">
                    Long Text
                  </span>
                )}
              </div>
              <p className="text-[11px] text-[#D2C5B2] leading-snug">
                {activeModelMeta.description}
              </p>
              <p className="text-[10px] font-mono text-[#9B8F7E] truncate">{activeModelMeta.id}</p>
            </div>
          )}

          {modelsMsg && <p className="text-[11px] text-[#DCC399]">{modelsMsg}</p>}
        </div>

        {/* SAPA-aligned Safety Filter Level */}
        <div className="space-y-1.5 pt-1">
          <div className="text-xs font-bold text-[#D2C5B2]">Safety Filter Level</div>
          <div className="grid grid-cols-3 gap-1.5">
            {safetyOptions.map((opt) => (
              <button
                key={opt.value}
                onClick={() => setDraft({ ...draft, safety_threshold: opt.value })}
                className={`py-1.5 rounded-lg text-xs font-bold border ${
                  draft.safety_threshold === opt.value
                    ? "bg-[#2E2923] border-[#F2C36B] text-[#F2C36B]"
                    : "bg-[#110E08] border-[#4E4637] text-[#9B8F7E]"
                }`}
              >
                {opt.label}
              </button>
            ))}
          </div>
          <p className="text-[11px] text-[#9B8F7E]">
            Applies to Gemini harm categories for dark-fantasy combat & dialogue.
          </p>
        </div>

        <button
          onClick={() => onTestConnection(draft)}
          className="w-full py-2 rounded-lg bg-[#231F19] border border-[#F2C36B]/60 text-xs font-bold text-[#F2C36B]"
        >
          Test Connection
        </button>
      </div>

      {/* Cloudflare Workers AI */}
      <div className="rounded-xl bg-[#1F1B15] border border-[#4E4637] p-4 space-y-3">
        <h2 className="font-serif text-sm font-bold text-[#F2C36B]">
          Image Generator (Cloudflare Workers AI)
        </h2>
        <input
          value={draft.cloudflare_account_id}
          onChange={(e) => setDraft({ ...draft, cloudflare_account_id: e.target.value })}
          placeholder="Cloudflare Account ID"
          className="w-full px-3 py-2 rounded-lg bg-[#110E08] border border-[#4E4637] text-xs font-mono"
        />
        <input
          type="password"
          value={draft.cloudflare_api_token}
          onChange={(e) => setDraft({ ...draft, cloudflare_api_token: e.target.value })}
          placeholder="Cloudflare API Token"
          className="w-full px-3 py-2 rounded-lg bg-[#110E08] border border-[#4E4637] text-xs"
        />
        <div className="text-[11px] font-mono text-[#9B8F7E]">
          Chain: flux-2-klein-9b → lucid-origin → flux-1-schnell
        </div>
        <button
          onClick={onClearCache}
          className="w-full py-2 rounded-lg bg-[#110E08] border border-[#4E4637] text-xs font-bold text-[#D2C5B2]"
        >
          Clear Image Cache ({(cacheBytes / (1024 * 1024)).toFixed(1)} MB)
        </button>
      </div>

      <button
        onClick={() => onSave(draft)}
        className="w-full py-3 rounded-lg bg-[#F2C36B] text-[#412D00] font-bold text-sm"
      >
        Save Settings
      </button>
    </div>
  );
}

function GeminiGuideModal({
  onClose,
  onCopy,
}: {
  onClose: () => void;
  onCopy: (msg: string) => void;
}) {
  const [copied, setCopied] = useState<string | null>(null);
  const copyText = async (label: string, text: string) => {
    await navigator.clipboard?.writeText(text);
    setCopied(label);
    onCopy(`${label} copied for Gemini App!`);
    setTimeout(() => setCopied(null), 1800);
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/80 flex items-end justify-center">
      <div className="w-full max-w-[430px] max-h-[88vh] overflow-y-auto rounded-t-2xl bg-[#1F1B15] border-t border-[#F2C36B]/60 p-4 space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="font-serif text-lg font-bold text-[#F2C36B]">Gemini Authoring Guide</h2>
            <p className="text-xs text-[#9B8F7E]">Generate modular .zip story packs</p>
          </div>
          <button
            onClick={onClose}
            className="p-2 rounded-full bg-[#2E2923] text-[#EAE1D7]"
            aria-label="Close"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="rounded-xl bg-[#110E08] border border-[#4E4637] p-3 space-y-2">
          <div className="font-bold text-sm text-[#EAE1D7]">Prompt 1: Core Story Files</div>
          <p className="text-xs text-[#9B8F7E]">
            Generates manifest.md, world.md, backgrounds.md, npcs.md, items.md, and flags.md.
          </p>
          <button
            onClick={() => copyText("Prompt 1", GEMINI_PROMPT_1)}
            className="w-full py-2 rounded-lg bg-[#F2C36B] text-[#412D00] font-bold text-xs flex items-center justify-center gap-1.5"
          >
            {copied === "Prompt 1" ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
            Copy Prompt 1
          </button>
        </div>

        <div className="rounded-xl bg-[#110E08] border border-[#4E4637] p-3 space-y-2">
          <div className="font-bold text-sm text-[#EAE1D7]">Prompt 2: Modular Chapters</div>
          <p className="text-xs text-[#9B8F7E]">
            Generates chapters/01_prologue.md with choices, DC checks, combat, and flags.
          </p>
          <button
            onClick={() => copyText("Prompt 2", GEMINI_PROMPT_2)}
            className="w-full py-2 rounded-lg bg-[#231F19] border border-[#F2C36B]/70 text-[#F2C36B] font-bold text-xs flex items-center justify-center gap-1.5"
          >
            {copied === "Prompt 2" ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
            Copy Prompt 2
          </button>
        </div>

        <div className="rounded-xl bg-[#110E08] border border-[#4E4637] p-3 space-y-1.5">
          <div className="font-bold text-sm text-[#EAE1D7]">ZIP Structure Checklist</div>
          <pre className="font-mono text-[11px] text-[#DCC399] leading-relaxed whitespace-pre">
            {ZIP_CHECKLIST_TREE}
          </pre>
        </div>
      </div>
    </div>
  );
}
