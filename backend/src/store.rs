use crate::domain::{DomainError, Role, RoleSkill, Skill, SkillId, UserId};
use crate::graph::SkillGraph;
use crate::seed::ROLES;
use rusqlite::{params, Connection};
use std::collections::HashMap;
use std::path::Path;
use tokio::sync::Mutex;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS skills (id INTEGER PRIMARY KEY, name TEXT NOT NULL, parent_id INTEGER);
CREATE TABLE IF NOT EXISTS roles (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE, description TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS role_skills (role_id INTEGER NOT NULL, skill_id INTEGER NOT NULL, required_level INTEGER NOT NULL, PRIMARY KEY (role_id, skill_id));
CREATE TABLE IF NOT EXISTS users (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, goal_kind TEXT NOT NULL, goal_label TEXT NOT NULL, goal_free_text TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS user_skills (user_id INTEGER NOT NULL, skill_id INTEGER NOT NULL, level INTEGER NOT NULL, years_experience REAL NOT NULL DEFAULT 0, PRIMARY KEY (user_id, skill_id));
CREATE TABLE IF NOT EXISTS goal_skills (user_id INTEGER NOT NULL, skill_id INTEGER NOT NULL, required_level INTEGER NOT NULL, source TEXT NOT NULL, PRIMARY KEY (user_id, skill_id));
CREATE TABLE IF NOT EXISTS paths (id INTEGER PRIMARY KEY AUTOINCREMENT, user_id INTEGER NOT NULL, goal_snapshot TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT (datetime('now')));
CREATE TABLE IF NOT EXISTS path_steps (id INTEGER PRIMARY KEY AUTOINCREMENT, path_id INTEGER NOT NULL, position INTEGER NOT NULL, skill_id INTEGER NOT NULL, target_level INTEGER NOT NULL, status TEXT NOT NULL, reason TEXT NOT NULL, blocked_by TEXT NOT NULL DEFAULT '[]');
";

/// One SQLite file, seeded from skills.json. The mutex keeps SQLite's single-connection
/// rule intact; tokio's mutex lets the lock cross an await. Each query locks inside a
/// block, so the borrow of the connection ends before the lock is released.
pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub async fn open(path: &Path) -> Result<Self, DomainError> {
        let conn = Connection::open(path).map_err(storage_err)?;
        conn.execute_batch(SCHEMA).map_err(storage_err)?;
        let store = Store {
            conn: Mutex::new(conn),
        };
        store.seed().await?;
        Ok(store)
    }

    pub async fn open_in_memory() -> Result<Self, DomainError> {
        let conn = Connection::open_in_memory().map_err(storage_err)?;
        conn.execute_batch(SCHEMA).map_err(storage_err)?;
        let store = Store {
            conn: Mutex::new(conn),
        };
        store.seed().await?;
        Ok(store)
    }

    async fn seed(&self) -> Result<(), DomainError> {
        let json = include_str!("../data/skills.json");
        let graph = SkillGraph::parse(json)?;
        let mut guard = self.conn.lock().await;
        let tx = guard.transaction().map_err(storage_err)?;
        for skill in graph.all() {
            tx.execute(
                "INSERT OR REPLACE INTO skills (id, name, parent_id) VALUES (?1, ?2, ?3)",
                params![skill.id, skill.name, skill.parent_id],
            )
            .map_err(storage_err)?;
        }
        for role in ROLES {
            tx.execute(
                "INSERT OR REPLACE INTO roles (name, description) VALUES (?1, ?2)",
                params![role.name, role.description],
            )
            .map_err(storage_err)?;
            let role_id = tx
                .query_row(
                    "SELECT id FROM roles WHERE name = ?1",
                    params![role.name],
                    |row| row.get::<_, i64>(0),
                )
                .map_err(storage_err)?;
            for (skill_id, level) in role.skills {
                tx.execute(
                    "INSERT OR REPLACE INTO role_skills (role_id, skill_id, required_level) VALUES (?1, ?2, ?3)",
                    params![role_id, skill_id, level],
                )
                .map_err(storage_err)?;
            }
        }
        tx.commit().map_err(storage_err)?;
        Ok(())
    }

    pub async fn graph(&self) -> Result<SkillGraph, DomainError> {
        let rows = {
            let guard = self.conn.lock().await;
            let mut stmt = guard
                .prepare("SELECT id, name, parent_id FROM skills ORDER BY id")
                .map_err(storage_err)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(Skill {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        parent_id: row.get(2)?,
                    })
                })
                .map_err(storage_err)?
                .filter_map(|r| r.ok())
                .collect::<Vec<Skill>>();
            rows
        };
        Ok(SkillGraph::new(rows))
    }

    pub async fn roles(&self) -> Result<Vec<Role>, DomainError> {
        let roles = {
            let guard = self.conn.lock().await;
            let mut stmt = guard
                .prepare("SELECT id, name, description FROM roles ORDER BY id")
                .map_err(storage_err)?;
            let rows = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .map_err(storage_err)?
                .filter_map(|r| r.ok())
                .collect::<Vec<(i64, String, String)>>();
            rows
        };
        let mut out = Vec::new();
        for (id, name, description) in roles {
            out.push(Role {
                id,
                name,
                description,
                required_skills: self.role_skills(id).await?,
            });
        }
        Ok(out)
    }

    async fn role_skills(&self, role_id: i64) -> Result<Vec<RoleSkill>, DomainError> {
        let guard = self.conn.lock().await;
        let mut stmt = guard
            .prepare(
                "SELECT rs.skill_id, s.name, rs.required_level FROM role_skills rs
                 JOIN skills s ON s.id = rs.skill_id
                 WHERE rs.role_id = ?1 ORDER BY rs.required_level DESC, s.name",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![role_id], |row| {
                Ok(RoleSkill {
                    skill_id: row.get(0)?,
                    name: row.get(1)?,
                    required_level: row.get::<_, i64>(2)? as u8,
                })
            })
            .map_err(storage_err)?
            .filter_map(|r| r.ok())
            .collect::<Vec<RoleSkill>>();
        Ok(rows)
    }

    pub async fn role_skill_pairs(
        &self,
        role_name: &str,
    ) -> Result<Vec<(SkillId, u8)>, DomainError> {
        let guard = self.conn.lock().await;
        let mut stmt = guard
            .prepare(
                "SELECT rs.skill_id, rs.required_level FROM roles r
                 JOIN role_skills rs ON rs.role_id = r.id WHERE r.name = ?1",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![role_name], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)? as u8))
            })
            .map_err(storage_err)?
            .filter_map(|r| r.ok())
            .collect::<Vec<(SkillId, u8)>>();
        Ok(rows)
    }

    pub async fn create_user(
        &self,
        name: &str,
        kind: &str,
        label: &str,
        free_text: &str,
    ) -> Result<UserId, DomainError> {
        let guard = self.conn.lock().await;
        guard
            .execute(
                "INSERT INTO users (name, goal_kind, goal_label, goal_free_text) VALUES (?1, ?2, ?3, ?4)",
                params![name, kind, label, free_text],
            )
            .map_err(storage_err)?;
        Ok(guard.last_insert_rowid())
    }

    pub async fn user_exists(&self, id: UserId) -> Result<bool, DomainError> {
        let guard = self.conn.lock().await;
        let count = guard
            .query_row(
                "SELECT count(*) FROM users WHERE id = ?1",
                params![id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(storage_err)?;
        Ok(count > 0)
    }

    pub async fn goal_of(&self, id: UserId) -> Result<(String, String, String), DomainError> {
        let guard = self.conn.lock().await;
        let row = guard.query_row(
            "SELECT goal_kind, goal_label, goal_free_text FROM users WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        );
        let row = row.map_err(|_| DomainError::UserNotFound(id))?;
        if row.1.is_empty() {
            return Err(DomainError::EmptyGoal);
        }
        Ok(row)
    }

    pub async fn set_goal(
        &self,
        id: UserId,
        kind: &str,
        label: &str,
        free_text: &str,
    ) -> Result<(), DomainError> {
        let guard = self.conn.lock().await;
        guard
            .execute(
                "UPDATE users SET goal_kind = ?2, goal_label = ?3, goal_free_text = ?4 WHERE id = ?1",
                params![id, kind, label, free_text],
            )
            .map_err(|_| DomainError::UserNotFound(id))?;
        Ok(())
    }

    pub async fn users(&self) -> Result<Vec<(UserId, String)>, DomainError> {
        let guard = self.conn.lock().await;
        let mut stmt = guard
            .prepare("SELECT id, name FROM users ORDER BY id")
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(storage_err)?
            .filter_map(|r| r.ok())
            .collect::<Vec<(UserId, String)>>();
        Ok(rows)
    }

    pub async fn set_user_skill(
        &self,
        user: UserId,
        skill: SkillId,
        level: u8,
        years: f64,
    ) -> Result<(), DomainError> {
        let guard = self.conn.lock().await;
        guard
            .execute(
                "INSERT INTO user_skills (user_id, skill_id, level, years_experience) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(user_id, skill_id) DO UPDATE SET level = ?3, years_experience = ?4",
                params![user, skill, level, years],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    pub async fn remove_user_skill(&self, user: UserId, skill: SkillId) -> Result<(), DomainError> {
        let guard = self.conn.lock().await;
        guard
            .execute(
                "DELETE FROM user_skills WHERE user_id = ?1 AND skill_id = ?2",
                params![user, skill],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    pub async fn user_skills(
        &self,
        user: UserId,
    ) -> Result<Vec<(SkillId, String, u8, f64)>, DomainError> {
        let guard = self.conn.lock().await;
        let mut stmt = guard
            .prepare(
                "SELECT us.skill_id, s.name, us.level, us.years_experience FROM user_skills us
                 JOIN skills s ON s.id = us.skill_id WHERE us.user_id = ?1 ORDER BY s.name",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![user], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get::<_, i64>(2)? as u8,
                    row.get(3)?,
                ))
            })
            .map_err(storage_err)?
            .filter_map(|r| r.ok())
            .collect::<Vec<(SkillId, String, u8, f64)>>();
        Ok(rows)
    }

    pub async fn levels(&self, user: UserId) -> Result<HashMap<SkillId, u8>, DomainError> {
        let skills = self.user_skills(user).await?;
        Ok(skills
            .into_iter()
            .map(|(id, _, level, _)| (id, level))
            .collect())
    }

    pub async fn add_goal_skill(
        &self,
        user: UserId,
        skill: SkillId,
        level: u8,
        source: &str,
    ) -> Result<(), DomainError> {
        let guard = self.conn.lock().await;
        guard
            .execute(
                "INSERT INTO goal_skills (user_id, skill_id, required_level, source) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(user_id, skill_id) DO UPDATE SET required_level = ?3, source = ?4",
                params![user, skill, level, source],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    pub async fn remove_goal_skill(&self, user: UserId, skill: SkillId) -> Result<(), DomainError> {
        let guard = self.conn.lock().await;
        guard
            .execute(
                "DELETE FROM goal_skills WHERE user_id = ?1 AND skill_id = ?2",
                params![user, skill],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    pub async fn clear_goal_skills(&self, user: UserId) -> Result<(), DomainError> {
        let guard = self.conn.lock().await;
        guard
            .execute("DELETE FROM goal_skills WHERE user_id = ?1", params![user])
            .map_err(storage_err)?;
        Ok(())
    }

    pub async fn goal_skills(&self, user: UserId) -> Result<Vec<(SkillId, u8)>, DomainError> {
        let guard = self.conn.lock().await;
        let mut stmt = guard
            .prepare("SELECT skill_id, required_level FROM goal_skills WHERE user_id = ?1 ORDER BY skill_id")
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![user], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)? as u8))
            })
            .map_err(storage_err)?
            .filter_map(|r| r.ok())
            .collect::<Vec<(SkillId, u8)>>();
        Ok(rows)
    }

    /// Replaces the user's path and returns the new path id.
    pub async fn save_path(
        &self,
        user: UserId,
        goal_snapshot: &str,
        steps: &[(usize, SkillId, u8, &str, &str, String)],
    ) -> Result<i64, DomainError> {
        let mut guard = self.conn.lock().await;
        let tx = guard.transaction().map_err(storage_err)?;
        tx.execute(
            "INSERT INTO paths (user_id, goal_snapshot) VALUES (?1, ?2)",
            params![user, goal_snapshot],
        )
        .map_err(storage_err)?;
        let path_id = tx.last_insert_rowid();
        for (position, skill_id, target, status, reason, blocked_by) in steps {
            tx.execute(
                "INSERT INTO path_steps (path_id, position, skill_id, target_level, status, reason, blocked_by) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![path_id, position, skill_id, target, status, reason, blocked_by],
            )
            .map_err(storage_err)?;
        }
        tx.commit().map_err(storage_err)?;
        Ok(path_id)
    }

    pub async fn latest_path_id(&self, user: UserId) -> Result<Option<i64>, DomainError> {
        let guard = self.conn.lock().await;
        let found = guard.query_row(
            "SELECT id FROM paths WHERE user_id = ?1 ORDER BY id DESC LIMIT 1",
            params![user],
            |row| row.get::<_, i64>(0),
        );
        match found {
            Ok(id) => Ok(Some(id)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(storage_err(e)),
        }
    }

    pub async fn path_steps(
        &self,
        path_id: i64,
    ) -> Result<Vec<(i64, usize, SkillId, u8, String, String, String)>, DomainError> {
        let guard = self.conn.lock().await;
        let mut stmt = guard
            .prepare("SELECT id, position, skill_id, target_level, status, reason, blocked_by FROM path_steps WHERE path_id = ?1 ORDER BY position")
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![path_id], |row| {
                Ok((
                    row.get(0)?,
                    row.get::<_, i64>(1)? as usize,
                    row.get(2)?,
                    row.get::<_, i64>(3)? as u8,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            })
            .map_err(storage_err)?
            .filter_map(|r| r.ok())
            .collect::<Vec<(i64, usize, SkillId, u8, String, String, String)>>();
        Ok(rows)
    }

    pub async fn step_target(
        &self,
        user: UserId,
        step_id: i64,
    ) -> Result<Option<(SkillId, u8)>, DomainError> {
        let path_id = self.latest_path_id(user).await?;
        let Some(path_id) = path_id else {
            return Ok(None);
        };
        let steps = self.path_steps(path_id).await?;
        Ok(steps
            .into_iter()
            .find(|(id, _, _, _, _, _, _)| *id == step_id)
            .map(|(_, _, skill, target, _, _, _)| (skill, target)))
    }
}

fn storage_err(e: rusqlite::Error) -> DomainError {
    DomainError::Storage(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn store() -> Store {
        Store::open_in_memory().await.expect("store")
    }

    #[test]
    fn seeds_the_graph_and_the_roles() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let store = store().await;
            let graph = store.graph().await.unwrap();
            assert!(graph.get(92).is_some(), "SQL must be seeded");
            assert_eq!(graph.get(14).unwrap().parent_id, Some(92));
            let roles = store.roles().await.unwrap();
            assert!(!roles.is_empty());
            assert!(roles[0]
                .required_skills
                .iter()
                .any(|s| s.required_level > 0));
        });
    }

    #[test]
    fn user_skills_round_trip_and_levels_are_a_map() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let store = store().await;
            let user = store
                .create_user("Ada", "role", "Data Engineer", "")
                .await
                .unwrap();
            store.set_user_skill(user, 92, 3, 2.0).await.unwrap();
            store.set_user_skill(user, 92, 4, 3.0).await.unwrap();
            let levels = store.levels(user).await.unwrap();
            assert_eq!(levels[&92], 4);
            store.remove_user_skill(user, 92).await.unwrap();
            assert!(store.levels(user).await.unwrap().is_empty());
        });
    }

    #[test]
    fn a_path_is_persisted_and_steps_get_ids() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let store = store().await;
            let user = store
                .create_user("Ada", "role", "Data Engineer", "")
                .await
                .unwrap();
            let steps = vec![
                (1usize, 92i64, 4u8, "active", "required", "[]".to_string()),
                (2, 14, 4, "pending", "prerequisite", "[92]".to_string()),
            ];
            let path_id = store
                .save_path(user, "Data Engineer", &steps)
                .await
                .unwrap();
            let saved = store.path_steps(path_id).await.unwrap();
            assert_eq!(saved.len(), 2);
            assert_eq!(saved[0].1, 1);
            let (skill, target) = store.step_target(user, saved[0].0).await.unwrap().unwrap();
            assert_eq!((skill, target), (92, 4));
        });
    }
}
