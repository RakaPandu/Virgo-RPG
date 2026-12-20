# Virgo — Development Log

## v0.1.0 — 2026-12-20

### Architecture & Design
- **Product Direction:** Locked down Virgo as an Android-first RPG AI Storymaker built with **Tauri v2 Mobile (Rust core + React/TypeScript/Tailwind CSS)**.
- **Authoring Philosophy:** Separated authoring from gameplay so users can generate modular multi-file `.md` story packs externally (e.g. via Gemini App using `AUTHORING_GUIDE.md`) and import them as `.zip` archives.
- **UI System (Stitch):** Designed **Virgo — Obsidian & Antique Gold** (`#16130D`, `#F2C36B`, `Libre Baskerville`, `PT Sans`, `Source Code Pro`) across 8 mobile screens (`390x844`):
  1. Campaign Library (Home)
  2. Character Setup & Save Slots
  3. Play Screen (Core Narrative Loop)
  4. Character, Equipment & Inventory
  5. Story & Flag Journal
  6. Dice Roll & Turn-Lite Combat Overlay
  7. Settings & AI Configuration
  8. Gemini Guide Sheet (Authoring Kit)
- **Safety & Image Pipeline Alignment:** Adopted the `SafetyThreshold` filter pattern from **Project SAPA** (`BlockMediumAndAbove` / `BlockOnlyHigh` default / `BlockNone` across all 4 Gemini harm categories) and Cloudflare Workers AI multi-model fallback chain (`flux-2-klein-9b` -> `lucid-origin` -> `flux-1-schnell`).

### Implementation Milestones
- **`virgo-core` Rust Engine (`crates/virgo-core/`):**
  - Dice engine (`dice.rs`): Standard `XdY+Z` / `XdY-Z` notation, Advantage/Disadvantage, Nat 20 / Nat 1 detection.
  - Condition DSL (`expr.rs`): Safe recursive-descent evaluator supporting `flag.*`, `stat.*`, `mod.*`, `item.*`, `equipped.*`, `hp`, `max_hp`, `ac`, `gold`.
  - Cartridge Parser & Validator (`cartridge.rs`): Parses `manifest.md`, `world.md`, `backgrounds.md`, `npcs.md`, `items.md`, `flags.md`, and `chapters/*.md`; validates cross-file references and outputs copy-ready Gemini fix prompts on error. Fixed YAML block scalar indentation preservation (`|` / `>`) caught during integration testing.
  - DnD-Lite Rules & Combat (`rules.rs`): 6 ability scores, derived AC, 8 equipment slots with swap/unequip capacity checks, stackable inventory, and turn-lite combat resolution.
  - SQLite Persistence (`db.rs`): Local-first `modules`, `saves`, `turn_logs`, and `app_config` tables via `rusqlite` (bundled).
  - Hybrid AI GM Client (`ai_gm.rs`): BYOK Gemini API + OpenAI-compatible client with deterministic Rust referee validation of AI-proposed checks and effects.
  - Cloudflare Image Client (`cloudflare.rs`): Fallback chain + prompt sanitization + SHA-256 disk caching.
- **Tauri v2 App Shell (`src-tauri/`):** Wired all IPC commands, enabled `protocol-asset` for local/bundled artwork, and added automatic first-launch seeding of the bundled starter campaign.
- **Starter Campaign & Visual Assets:**
  - Created `starter-campaigns/ashfall-citadel/` (*The Ashfall Citadel*) with 2 playable backgrounds, 6 items, 7 flags, NPCs, branching gate choices, and a turn-lite skirmish.
  - Generated and integrated Virgo app icon set (`src-tauri/icons/`) across Android, Windows, iOS, and macOS.
  - Integrated pre-bundled cover, background portraits, and opening scene illustration into `starter-campaigns/ashfall-citadel/assets/`.

### Verification
- `cargo test` (`virgo-core` unit tests): **5/5 passed**
- `cargo test --test engine_tests`: **2/2 passed** (`ashfall-citadel` validates with 0 issues)
- `npm run build` (`tsc && vite build`): **passed** (`dist/assets/index-D361vKRo.js`)
- `cargo check -p virgo-app`: **passed** (0 errors, 0 warnings)
- `npx tauri android build --apk --debug --target aarch64`: **passed** (`app-universal-debug.apk`, 188.47 MB debug build)

### Next Planned Milestones
- Build signed, minified **release** APK/AAB for compact daily installation (~15-25 MB target).
- Add item & NPC portrait resolution alongside scene and background art.
- Expand Journal with branch replay / save-slot duplication UI.
- Add automated GitHub Actions CI for `cargo test` and `npm run build`.
