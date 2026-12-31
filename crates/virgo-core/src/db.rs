use crate::error::VirgoError;
use crate::models::{
    AppConfig, CharacterState, CodexEntry, CombatState, DynamicChoice, EndingSummary,
    EquipmentSlot, FlagValue, InventoryEntry, ModuleProgress, ModuleSummary, SaveSummary,
    TurnLogEntry, UnlockedEndingRecord,
};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::collections::BTreeMap;
use std::path::Path;
use uuid::Uuid;

pub struct StoredSave {
    pub id: String,
    pub module_id: String,
    pub slot_name: String,
    pub character: CharacterState,
    pub current_scene_id: String,
    pub flags: BTreeMap<String, FlagValue>,
    pub inventory: Vec<InventoryEntry>,
    pub equipment: BTreeMap<EquipmentSlot, String>,
    pub combat: Option<CombatState>,
    pub dynamic_choices: Vec<DynamicChoice>,
    pub ending_reached: Option<EndingSummary>,
    pub checkpoint_json: Option<String>,
    pub hero_points: u32,
    pub pinned_memories: Vec<String>,
    pub story_summary: String,
    pub prev_turn_json: Option<String>,
    pub reputation_tags: Vec<String>,
    pub codex: Vec<CodexEntry>,
    pub shop_open: bool,
    pub offline_mode: bool,
    pub updated_at: String,
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, VirgoError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, VirgoError> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), VirgoError> {
        self.conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS modules (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                version TEXT NOT NULL,
                author TEXT NOT NULL DEFAULT '',
                genre TEXT NOT NULL DEFAULT 'Dark Fantasy',
                accent_color TEXT NOT NULL DEFAULT '#D4AF37',
                synopsis TEXT NOT NULL DEFAULT '',
                path TEXT NOT NULL,
                imported_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS saves (
                id TEXT PRIMARY KEY,
                module_id TEXT NOT NULL,
                slot_name TEXT NOT NULL,
                character_json TEXT NOT NULL,
                current_scene_id TEXT NOT NULL,
                flags_json TEXT NOT NULL,
                inventory_json TEXT NOT NULL,
                equipment_json TEXT NOT NULL,
                combat_json TEXT,
                dynamic_choices_json TEXT NOT NULL DEFAULT '[]',
                ending_json TEXT,
                offline_mode INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL,
                FOREIGN KEY(module_id) REFERENCES modules(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS turn_logs (
                id TEXT PRIMARY KEY,
                save_id TEXT NOT NULL,
                turn_number INTEGER NOT NULL,
                scene_id TEXT NOT NULL,
                player_action TEXT NOT NULL,
                narration TEXT NOT NULL,
                npc_dialogue_json TEXT NOT NULL DEFAULT '[]',
                dice_rolls_json TEXT NOT NULL DEFAULT '[]',
                created_at TEXT NOT NULL,
                FOREIGN KEY(save_id) REFERENCES saves(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS app_config (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                config_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS module_progress (
                module_id TEXT PRIMARY KEY,
                unlocked_endings_json TEXT NOT NULL DEFAULT '[]',
                visited_scenes_json TEXT NOT NULL DEFAULT '[]',
                seen_flags_json TEXT NOT NULL DEFAULT '{}',
                discovered_codex_json TEXT NOT NULL DEFAULT '[]',
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS branch_snapshots (
                module_id TEXT NOT NULL,
                scene_id TEXT NOT NULL,
                save_json TEXT NOT NULL,
                turn_number INTEGER NOT NULL DEFAULT 1,
                updated_at TEXT NOT NULL,
                PRIMARY KEY (module_id, scene_id)
            );
            ",
        )?;
        // Safe migrations for existing saves created before dynamic choices & endings.
        let _ = self.conn.execute(
            "ALTER TABLE saves ADD COLUMN dynamic_choices_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = self
            .conn
            .execute("ALTER TABLE saves ADD COLUMN ending_json TEXT", []);
        let _ = self
            .conn
            .execute("ALTER TABLE saves ADD COLUMN checkpoint_json TEXT", []);
        let _ = self.conn.execute(
            "ALTER TABLE saves ADD COLUMN hero_points INTEGER NOT NULL DEFAULT 3",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE saves ADD COLUMN pinned_memories_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE saves ADD COLUMN story_summary TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = self
            .conn
            .execute("ALTER TABLE saves ADD COLUMN prev_turn_json TEXT", []);
        let _ = self.conn.execute(
            "ALTER TABLE saves ADD COLUMN reputation_tags_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE saves ADD COLUMN codex_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE saves ADD COLUMN shop_open INTEGER NOT NULL DEFAULT 0",
            [],
        );
        Ok(())
    }

    pub fn upsert_module(
        &self,
        id: &str,
        title: &str,
        version: &str,
        author: &str,
        genre: &str,
        accent_color: &str,
        synopsis: &str,
        path: &str,
    ) -> Result<(), VirgoError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO modules (id, title, version, author, genre, accent_color, synopsis, path, imported_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               version = excluded.version,
               author = excluded.author,
               genre = excluded.genre,
               accent_color = excluded.accent_color,
               synopsis = excluded.synopsis,
               path = excluded.path,
               imported_at = excluded.imported_at",
            params![id, title, version, author, genre, accent_color, synopsis, path, now],
        )?;
        Ok(())
    }

    pub fn list_modules(&self) -> Result<Vec<ModuleSummary>, VirgoError> {
        let mut stmt = self.conn.prepare(
            "SELECT m.id, m.title, m.version, m.author, m.genre, m.accent_color, m.synopsis, m.path, m.imported_at,
                    (SELECT COUNT(*) FROM saves s WHERE s.module_id = m.id) AS save_count
             FROM modules m
             ORDER BY m.imported_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ModuleSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                version: row.get(2)?,
                author: row.get(3)?,
                genre: row.get(4)?,
                accent_color: row.get(5)?,
                synopsis: row.get(6)?,
                path: row.get(7)?,
                imported_at: row.get(8)?,
                save_count: row.get::<_, i64>(9)? as u32,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_module_path(&self, module_id: &str) -> Result<String, VirgoError> {
        self.conn
            .query_row(
                "SELECT path FROM modules WHERE id = ?1",
                params![module_id],
                |row| row.get(0),
            )
            .map_err(|_| VirgoError::NotFound(format!("Module '{module_id}' not found")))
    }

    pub fn save_game(&self, save: &StoredSave) -> Result<(), VirgoError> {
        let character_json = serde_json::to_string(&save.character)?;
        let flags_json = serde_json::to_string(&save.flags)?;
        let inventory_json = serde_json::to_string(&save.inventory)?;
        let equipment_json = serde_json::to_string(&save.equipment)?;
        let combat_json = save
            .combat
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let dynamic_choices_json = serde_json::to_string(&save.dynamic_choices)?;
        let ending_json = save
            .ending_reached
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let pinned_json = serde_json::to_string(&save.pinned_memories)?;
        let rep_json = serde_json::to_string(&save.reputation_tags)?;
        let codex_json = serde_json::to_string(&save.codex)?;
        let now = Utc::now().to_rfc3339();

        self.conn.execute(
            "INSERT INTO saves (id, module_id, slot_name, character_json, current_scene_id, flags_json, inventory_json, equipment_json, combat_json, dynamic_choices_json, ending_json, checkpoint_json, hero_points, pinned_memories_json, story_summary, prev_turn_json, reputation_tags_json, codex_json, shop_open, offline_mode, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
             ON CONFLICT(id) DO UPDATE SET
               slot_name = excluded.slot_name,
               character_json = excluded.character_json,
               current_scene_id = excluded.current_scene_id,
               flags_json = excluded.flags_json,
               inventory_json = excluded.inventory_json,
               equipment_json = excluded.equipment_json,
               combat_json = excluded.combat_json,
               dynamic_choices_json = excluded.dynamic_choices_json,
               ending_json = excluded.ending_json,
               checkpoint_json = excluded.checkpoint_json,
               hero_points = excluded.hero_points,
               pinned_memories_json = excluded.pinned_memories_json,
               story_summary = excluded.story_summary,
               prev_turn_json = excluded.prev_turn_json,
               reputation_tags_json = excluded.reputation_tags_json,
               codex_json = excluded.codex_json,
               shop_open = excluded.shop_open,
               offline_mode = excluded.offline_mode,
               updated_at = excluded.updated_at",
            params![
                save.id,
                save.module_id,
                save.slot_name,
                character_json,
                save.current_scene_id,
                flags_json,
                inventory_json,
                equipment_json,
                combat_json,
                dynamic_choices_json,
                ending_json,
                save.checkpoint_json,
                save.hero_points as i64,
                pinned_json,
                save.story_summary,
                save.prev_turn_json,
                rep_json,
                codex_json,
                if save.shop_open { 1 } else { 0 },
                if save.offline_mode { 1 } else { 0 },
                now
            ],
        )?;
        Ok(())
    }

    pub fn load_save(&self, save_id: &str) -> Result<StoredSave, VirgoError> {
        let row = self
            .conn
            .query_row(
                "SELECT id, module_id, slot_name, character_json, current_scene_id, flags_json, inventory_json, equipment_json, combat_json, dynamic_choices_json, ending_json, checkpoint_json, hero_points, pinned_memories_json, story_summary, prev_turn_json, reputation_tags_json, codex_json, shop_open, offline_mode, updated_at
                 FROM saves WHERE id = ?1",
                params![save_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, Option<String>>(8)?,
                        r.get::<_, String>(9)?,
                        r.get::<_, Option<String>>(10)?,
                        r.get::<_, Option<String>>(11)?,
                        r.get::<_, i64>(12)?,
                        r.get::<_, String>(13)?,
                        r.get::<_, String>(14)?,
                        r.get::<_, Option<String>>(15)?,
                        r.get::<_, String>(16)?,
                        r.get::<_, String>(17)?,
                        r.get::<_, i32>(18)?,
                        r.get::<_, i32>(19)?,
                        r.get::<_, String>(20)?,
                    ))
                },
            )
            .map_err(|_| VirgoError::NotFound(format!("Save '{save_id}' not found")))?;

        Ok(StoredSave {
            id: row.0,
            module_id: row.1,
            slot_name: row.2,
            character: serde_json::from_str(&row.3)?,
            current_scene_id: row.4,
            flags: serde_json::from_str(&row.5)?,
            inventory: serde_json::from_str(&row.6)?,
            equipment: serde_json::from_str(&row.7)?,
            combat: row.8.map(|s| serde_json::from_str(&s)).transpose()?,
            dynamic_choices: serde_json::from_str(&row.9).unwrap_or_default(),
            ending_reached: row.10.and_then(|s| serde_json::from_str(&s).ok()),
            checkpoint_json: row.11,
            hero_points: row.12.max(0) as u32,
            pinned_memories: serde_json::from_str(&row.13).unwrap_or_default(),
            story_summary: row.14,
            prev_turn_json: row.15,
            reputation_tags: serde_json::from_str(&row.16).unwrap_or_default(),
            codex: serde_json::from_str(&row.17).unwrap_or_default(),
            shop_open: row.18 != 0,
            offline_mode: row.19 != 0,
            updated_at: row.20,
        })
    }

    pub fn list_saves(&self, module_id: &str) -> Result<Vec<SaveSummary>, VirgoError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, module_id, slot_name, character_json, current_scene_id, updated_at
             FROM saves WHERE module_id = ?1 ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map(params![module_id], |r| {
            let char_json: String = r.get(3)?;
            let ch: CharacterState = serde_json::from_str(&char_json).unwrap_or(CharacterState {
                name: "Unknown".to_string(),
                background_id: String::new(),
                background_name: String::new(),
                portrait_prompt: String::new(),
                base_stats: Default::default(),
                hp: 0,
                max_hp: 0,
                gold: 0,
                level: 1,
                xp: 0,
                unspent_stat_points: 0,
            });
            Ok(SaveSummary {
                id: r.get(0)?,
                module_id: r.get(1)?,
                slot_name: r.get(2)?,
                character_name: ch.name,
                current_scene_id: r.get(4)?,
                hp: ch.hp,
                max_hp: ch.max_hp,
                gold: ch.gold,
                updated_at: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_save(&self, save_id: &str) -> Result<(), VirgoError> {
        self.conn
            .execute("DELETE FROM saves WHERE id = ?1", params![save_id])?;
        Ok(())
    }

    pub fn duplicate_save(&self, source_save_id: &str, new_slot_name: &str) -> Result<String, VirgoError> {
        let mut save = self.load_save(source_save_id)?;
        let new_id = Uuid::new_v4().to_string();
        save.id = new_id.clone();
        save.slot_name = new_slot_name.to_string();
        self.save_game(&save)?;

        let logs = self.list_turn_logs(source_save_id, 500)?;
        for log in logs {
            self.append_turn_log(&new_id, &log)?;
        }
        Ok(new_id)
    }

    pub fn delete_last_turn_log(&self, save_id: &str) -> Result<(), VirgoError> {
        self.conn.execute(
            "DELETE FROM turn_logs WHERE id = (
                SELECT id FROM turn_logs WHERE save_id = ?1 ORDER BY turn_number DESC LIMIT 1
            )",
            params![save_id],
        )?;
        Ok(())
    }

    pub fn next_turn_number(&self, save_id: &str) -> Result<u32, VirgoError> {
        let max_turn: Option<i64> = self.conn.query_row(
            "SELECT MAX(turn_number) FROM turn_logs WHERE save_id = ?1",
            params![save_id],
            |r| r.get(0),
        )?;
        Ok(max_turn.unwrap_or(0) as u32 + 1)
    }

    pub fn append_turn_log(&self, save_id: &str, entry: &TurnLogEntry) -> Result<(), VirgoError> {
        self.conn.execute(
            "INSERT INTO turn_logs (id, save_id, turn_number, scene_id, player_action, narration, npc_dialogue_json, dice_rolls_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                entry.id,
                save_id,
                entry.turn_number as i64,
                entry.scene_id,
                entry.player_action,
                entry.narration,
                serde_json::to_string(&entry.npc_dialogue)?,
                serde_json::to_string(&entry.dice_rolls)?,
                entry.created_at
            ],
        )?;
        Ok(())
    }

    pub fn list_turn_logs(&self, save_id: &str, limit: usize) -> Result<Vec<TurnLogEntry>, VirgoError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, turn_number, scene_id, player_action, narration, npc_dialogue_json, dice_rolls_json, created_at
             FROM turn_logs WHERE save_id = ?1 ORDER BY turn_number DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![save_id, limit as i64], |r| {
            let dlg_json: String = r.get(5)?;
            let dice_json: String = r.get(6)?;
            Ok(TurnLogEntry {
                id: r.get(0)?,
                turn_number: r.get::<_, i64>(1)? as u32,
                scene_id: r.get(2)?,
                player_action: r.get(3)?,
                narration: r.get(4)?,
                npc_dialogue: serde_json::from_str(&dlg_json).unwrap_or_default(),
                dice_rolls: serde_json::from_str(&dice_json).unwrap_or_default(),
                created_at: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        out.reverse();
        Ok(out)
    }

    pub fn load_config(&self) -> Result<AppConfig, VirgoError> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT config_json FROM app_config WHERE id = 1", [], |r| {
                r.get(0)
            })
            .ok();
        match raw {
            Some(s) => Ok(serde_json::from_str(&s).unwrap_or_default()),
            None => Ok(AppConfig::default()),
        }
    }

    pub fn save_config(&self, config: &AppConfig) -> Result<(), VirgoError> {
        let json = serde_json::to_string(config)?;
        self.conn.execute(
            "INSERT INTO app_config (id, config_json) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET config_json = excluded.config_json",
            params![json],
        )?;
        Ok(())
    }

    pub fn load_module_progress(&self, module_id: &str) -> Result<ModuleProgress, VirgoError> {
        let row = self.conn.query_row(
            "SELECT unlocked_endings_json, visited_scenes_json, seen_flags_json, discovered_codex_json
             FROM module_progress WHERE module_id = ?1",
            params![module_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        );
        match row {
            Ok((endings_j, scenes_j, flags_j, codex_j)) => Ok(ModuleProgress {
                module_id: module_id.to_string(),
                unlocked_endings: serde_json::from_str::<Vec<UnlockedEndingRecord>>(&endings_j)
                    .unwrap_or_default(),
                visited_scenes: serde_json::from_str(&scenes_j).unwrap_or_default(),
                seen_flags: serde_json::from_str(&flags_j).unwrap_or_default(),
                discovered_codex: serde_json::from_str(&codex_j).unwrap_or_default(),
                total_endings: 0,
                total_scenes: 0,
                completion_percent: 0,
            }),
            Err(_) => Ok(ModuleProgress {
                module_id: module_id.to_string(),
                unlocked_endings: Vec::new(),
                visited_scenes: Vec::new(),
                seen_flags: BTreeMap::new(),
                discovered_codex: Vec::new(),
                total_endings: 0,
                total_scenes: 0,
                completion_percent: 0,
            }),
        }
    }

    pub fn save_module_progress(&self, progress: &ModuleProgress) -> Result<(), VirgoError> {
        let endings_j = serde_json::to_string(&progress.unlocked_endings)?;
        let scenes_j = serde_json::to_string(&progress.visited_scenes)?;
        let flags_j = serde_json::to_string(&progress.seen_flags)?;
        let codex_j = serde_json::to_string(&progress.discovered_codex)?;
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO module_progress (module_id, unlocked_endings_json, visited_scenes_json, seen_flags_json, discovered_codex_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(module_id) DO UPDATE SET
               unlocked_endings_json = excluded.unlocked_endings_json,
               visited_scenes_json = excluded.visited_scenes_json,
               seen_flags_json = excluded.seen_flags_json,
               discovered_codex_json = excluded.discovered_codex_json,
               updated_at = excluded.updated_at",
            params![progress.module_id, endings_j, scenes_j, flags_j, codex_j, now],
        )?;
        Ok(())
    }

    pub fn record_branch_snapshot(
        &self,
        module_id: &str,
        scene_id: &str,
        turn_number: u32,
        save_json: &str,
    ) -> Result<(), VirgoError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO branch_snapshots (module_id, scene_id, save_json, turn_number, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(module_id, scene_id) DO UPDATE SET
               save_json = excluded.save_json,
               turn_number = excluded.turn_number,
               updated_at = excluded.updated_at",
            params![module_id, scene_id, save_json, turn_number as i64, now],
        )?;
        Ok(())
    }

    pub fn load_branch_snapshot(
        &self,
        module_id: &str,
        scene_id: &str,
    ) -> Result<(String, u32), VirgoError> {
        self.conn
            .query_row(
                "SELECT save_json, turn_number FROM branch_snapshots WHERE module_id = ?1 AND scene_id = ?2",
                params![module_id, scene_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u32)),
            )
            .map_err(|_| VirgoError::NotFound(format!("No snapshot saved for scene '{scene_id}'")))
    }

    pub fn list_branch_snapshot_ids(&self, module_id: &str) -> Result<Vec<String>, VirgoError> {
        let mut stmt = self.conn.prepare(
            "SELECT scene_id FROM branch_snapshots WHERE module_id = ?1 ORDER BY scene_id ASC",
        )?;
        let rows = stmt.query_map(params![module_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}
