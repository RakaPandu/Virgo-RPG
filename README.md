# Virgo — Android RPG AI Storymaker

Virgo is a local-first **Android RPG AI Storymaker** powered by a deterministic **Rust game engine (`virgo-core`)** and **Tauri v2 Mobile**.

Instead of relying on unstructured AI chat that forgets your inventory or breaks story continuity, Virgo separates **Story Authoring** (modular `.md` story packs generated externally via Gemini App using `AUTHORING_GUIDE.md`) from **Deterministic Gameplay** (Rust validates and executes every stat, equipment bonus, d20 check, combat turn, and flag mutation).

## Key Features
- **Modular Markdown Story Packs (`.zip` / folder):** `manifest.md`, `world.md`, `backgrounds.md`, `npcs.md`, `items.md`, `flags.md`, `chapters/*.md`, and optional pre-bundled `assets/`.
- **DnD-Lite Ruleset (`virgo-core`):** 6 ability scores (`STR`–`CHA`), AC, 8 equipment slots, stackable inventory, d20 checks (Advantage/Disadvantage, Nat 1/20), and turn-lite combat.
- **Typed Flag & Condition DSL:** `bool`, `number`, and `string` flags with compound condition expressions.
- **Hybrid AI Game Master + Offline Mode:** BYOK Gemini API (default) or OpenAI-compatible endpoints with SAPA-aligned **Safety Filter Level** (`Medium` / `Relaxed` / `Off`), plus 100% offline deterministic mode.
- **Cloudflare Workers AI Art Pipeline:** On-demand scene artwork with fallback chain (`flux-2-klein-9b` -> `lucid-origin` -> `flux-1-schnell`) and local disk cache.
- **Built-in Gemini Authoring Guide:** Copy-paste prompts to create new `.zip` story packs right inside the app.

## Project Structure
```text
Virgo-RPG/
├── crates/virgo-core/     # Standalone Rust RPG engine, parser, rules, SQLite, AI GM & Cloudflare clients
├── src-tauri/             # Tauri v2 mobile/desktop wrapper & IPC commands
├── src/                   # React + TypeScript + Tailwind CSS UI (Obsidian & Antique Gold)
├── starter-campaigns/     # Bundled starter campaign: The Ashfall Citadel
├── AUTHORING_GUIDE.md     # Gemini App prompt kit for generating story packs
├── DEVLOG.md              # Development changelog & engineering notes
└── LICENSE                # MIT License
```

## Development

### Prerequisites
- Rust toolchain + Cargo (`aarch64-linux-android` target for Android builds)
- Node.js 20+ & npm
- Android Studio + SDK + NDK 27+ (for APK builds)

### Commands
```powershell
# Run Rust engine unit & integration tests
cargo test -p virgo-core

# Install frontend dependencies & run on Desktop (mobile viewport)
npm install
npm run tauri dev

# Build Android debug APK (arm64-v8a)
$env:NDK_HOME = $env:ANDROID_NDK_HOME
npx tauri android build --apk --debug --target aarch64
```

## License
Released under the [MIT License](LICENSE).
