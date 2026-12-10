use crate::security::{normalize_username, safe_timing_compare, sanitize_audit_metadata};
use crate::health_crypto::HealthCipher;
use chrono::{DateTime, Duration as ChronoDuration, NaiveDate, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::path::Path;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("Private data encryption unavailable or invalid")]
    Encryption,
    #[error("EMAIL_ALREADY_EXISTS")]
    EmailAlreadyExists,
    #[error("PROFILE_NOT_FOUND")]
    ProfileNotFound,
    #[error("USERNAME_NOT_AVAILABLE")]
    UsernameNotAvailable,
    #[error("USERNAME_CHANGE_LIMITED")]
    UsernameChangeLimited,
    #[error("Database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("Migration IO error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRecord {
    pub id: Uuid,
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub role: String,
    pub is_premium: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRecord {
    pub id: Uuid,
    pub display_name: String,
    pub user_mode: String,
    pub gender_mode: String,
    pub pronoun: String,
    pub custom_pronoun: Option<String>,
    pub body_relevant_mode: String,
    pub support_relationship: Option<String>,
    pub consent_confirmed: bool,
    pub religion: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
    pub location_privacy_mode: String,
    pub selected_conditions: Vec<String>,
    pub behaviour_focuses: Vec<String>,
    pub average_cycle_length: i32,
    pub average_period_length: i32,
    pub ai_messages_used_this_month: i32,
    pub ai_current_month: String,
    pub username: Option<String>,
    #[serde(rename = "username_normalized")]
    pub username_normalized: Option<String>,
    #[serde(rename = "username_updated_at")]
    pub username_updated_at: Option<String>,
    pub avatar: Option<String>,
    pub bio: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicProfileView {
    pub username: String,
    pub display_name: String,
    pub avatar: Option<String>,
    pub public_bio: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodLogRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub start_date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_date: Option<String>,
    pub flow_level: String,
    pub symptoms: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_encrypted: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BehaviourLogRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub log_date: String,
    pub mood: String,
    pub stress_level: i32,
    pub anxiety_level: i32,
    pub sleep_hours: f64,
    pub sleep_quality: i32,
    pub pain_level: i32,
    pub energy_level: i32,
    pub hydration_level: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow_level: Option<String>,
    pub symptoms: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_encrypted: Option<String>,
    pub crisis_flag: bool,
    pub flags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MedicalJournalRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub entry_date: String,
    pub category: String,
    pub title: String,
    pub symptoms: Vec<String>,
    pub pain_level: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mood: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub medicines_taken: Option<String>,
    pub doctor_visit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_appointment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_encrypted: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachment_path: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OtpVerifyOutcome {
    Verified,
    ExpiredOrNotFound,
    TooManyAttempts,
    Mismatch { attempt: i32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEventResponse {
    pub id: Uuid,
    pub event_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<String>,
    pub result: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<String>,
    pub timestamp: String,
    pub metadata: Value,
}

#[derive(Debug, Clone)]
pub struct NewAuditEvent {
    pub event_type: String,
    pub user_id: Option<Uuid>,
    pub request_id: Option<String>,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub result: &'static str,
    pub reason_code: Option<String>,
    pub metadata: Value,
}

fn fmt_ts(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Millis, true)
}

#[derive(Clone)]
pub struct PgStore {
    pool: PgPool,
    health_cipher: Option<HealthCipher>,
}

impl PgStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool, health_cipher: None }
    }

    pub fn with_health_cipher(pool: PgPool, cipher: HealthCipher) -> Self {
        Self { pool, health_cipher: Some(cipher) }
    }

    fn seal_note(&self, user: Uuid, record: Uuid, field: &str, note: Option<&str>) -> Result<Option<String>, StoreError> {
        note.map(|value| self.health_cipher.as_ref().ok_or(StoreError::Encryption)?
            .seal(user, record, field, value).map_err(|_| StoreError::Encryption)).transpose()
    }

    fn open_note(&self, user: Uuid, record: Uuid, field: &str, note: Option<String>) -> Result<Option<String>, StoreError> {
        note.map(|value| self.health_cipher.as_ref().ok_or(StoreError::Encryption)?
            .open(user, record, field, &value).map_err(|_| StoreError::Encryption)).transpose()
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn apply_migrations_from_dir(&self, dir: &Path) -> Result<(), StoreError> {
        let mut entries: Vec<_> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("sql"))
            .collect();
        entries.sort();

        for path in entries {
            let sql = std::fs::read_to_string(&path)?;
            sqlx::raw_sql(&sql).execute(&self.pool).await?;
        }
        Ok(())
    }

    async fn begin_service_tx(&self) -> Result<Transaction<'_, Postgres>, StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "SELECT set_config('lunacare.current_user_id', '', true), set_config('lunacare.current_user_role', 'USER', true), set_config('lunacare.service_context', 'trusted', true)",
        )
        .execute(&mut *tx)
        .await?;
        Ok(tx)
    }

    async fn begin_user_tx(&self, user_id: Uuid) -> Result<Transaction<'_, Postgres>, StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "SELECT set_config('lunacare.current_user_id', $1, true), set_config('lunacare.current_user_role', 'USER', true), set_config('lunacare.service_context', '', true)",
        )
        .bind(user_id.to_string())
        .execute(&mut *tx)
        .await?;
        Ok(tx)
    }

    async fn begin_user_service_tx(
        &self,
        user_id: Uuid,
    ) -> Result<Transaction<'_, Postgres>, StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "SELECT set_config('lunacare.current_user_id', $1, true), set_config('lunacare.current_user_role', 'USER', true), set_config('lunacare.service_context', 'trusted', true)",
        )
        .bind(user_id.to_string())
        .execute(&mut *tx)
        .await?;
        Ok(tx)
    }

    async fn begin_role_tx(
        &self,
        user_id: Option<Uuid>,
        role: &str,
    ) -> Result<Transaction<'_, Postgres>, StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "SELECT set_config('lunacare.current_user_id', $1, true), set_config('lunacare.current_user_role', $2, true), set_config('lunacare.service_context', '', true)",
        )
        .bind(user_id.map(|u| u.to_string()).unwrap_or_default())
        .bind(role)
        .execute(&mut *tx)
        .await?;
        Ok(tx)
    }

    // --- USERS & PROFILES ---

    pub async fn create_user_with_profile(
        &self,
        email: &str,
        phone: Option<&str>,
        password_hash: &str,
        display_name: &str,
    ) -> Result<(UserRecord, ProfileRecord), StoreError> {
        let mut tx = self.begin_service_tx().await?;
        let user_id = Uuid::new_v4();
        let now = Utc::now();
        let current_month = now.format("%Y-%m").to_string();
        let normalized_email = email.trim().to_lowercase();
        let cleaned_phone = phone.map(str::trim).filter(|p| !p.is_empty());

        let insert_user = sqlx::query(
            r#"
            INSERT INTO public.users (id, email, phone, password_hash, role, is_premium, created_at, updated_at)
            VALUES ($1, $2, $3, $4, 'USER', false, $5, $5)
            "#,
        )
        .bind(user_id)
        .bind(&normalized_email)
        .bind(cleaned_phone)
        .bind(password_hash)
        .bind(now)
        .execute(&mut *tx)
        .await;

        if let Err(err) = insert_user {
            if let sqlx::Error::Database(db_err) = &err {
                if db_err.code().as_deref() == Some("23505") {
                    return Err(StoreError::EmailAlreadyExists);
                }
            }
            return Err(StoreError::Sqlx(err));
        }

        sqlx::query(
            r#"
            INSERT INTO public.profiles (
                id, display_name, user_mode, gender_mode, pronoun, body_relevant_mode,
                consent_confirmed, location_privacy_mode, selected_conditions, behaviour_focuses,
                average_cycle_length, average_period_length, ai_messages_used_this_month,
                ai_current_month, role, is_premium, created_at, updated_at
            ) VALUES (
                $1, $2, 'SELF_TRACKING', 'PREFER_NOT_TO_SAY', 'PREFER_NOT_TO_SAY', 'PREFER_NOT_TO_SAY',
                false, 'OFF', '{}', '{}', 28, 5, 0, $3, 'USER', false, $4, $4
            )
            "#,
        )
        .bind(user_id)
        .bind(display_name.trim())
        .bind(&current_month)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        let user = self
            .get_user_by_id(user_id)
            .await?
            .ok_or(StoreError::ProfileNotFound)?;
        let profile = self
            .get_profile(user_id)
            .await?
            .ok_or(StoreError::ProfileNotFound)?;
        Ok((user, profile))
    }

    pub async fn get_user_by_id(&self, id: Uuid) -> Result<Option<UserRecord>, StoreError> {
        let mut tx = self.begin_service_tx().await?;
        let row = sqlx::query(
            "SELECT id, email, phone, password_hash, role, is_premium, created_at, updated_at FROM public.users WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(row.map(|r| map_user_row(&r)))
    }

    pub async fn get_user_by_email(&self, email: &str) -> Result<Option<UserRecord>, StoreError> {
        let normalized = email.trim().to_lowercase();
        let mut tx = self.begin_service_tx().await?;
        let row = sqlx::query(
            "SELECT id, email, phone, password_hash, role, is_premium, created_at, updated_at FROM public.users WHERE lower(email) = $1",
        )
        .bind(normalized)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(row.map(|r| map_user_row(&r)))
    }

    pub async fn find_or_create_phone_user(
        &self,
        phone: &str,
        phone_hash: &str,
    ) -> Result<UserRecord, StoreError> {
        let cleaned_phone = phone.trim();
        let mut tx = self.begin_service_tx().await?;
        if let Some(existing) = sqlx::query(
            "SELECT id, email, phone, password_hash, role, is_premium, created_at, updated_at FROM public.users WHERE phone = $1",
        )
        .bind(cleaned_phone)
        .fetch_optional(&mut *tx)
        .await?
        {
            tx.commit().await?;
            return Ok(map_user_row(&existing));
        }
        tx.commit().await?;

        let prefix_len = phone_hash.len().min(32);
        let synth_email = format!("phone_{}@lunacare.internal", &phone_hash[..prefix_len]);
        match self
            .create_user_with_profile(&synth_email, Some(cleaned_phone), "", "Phone Companion")
            .await
        {
            Ok((user, _)) => Ok(user),
            Err(StoreError::EmailAlreadyExists) => {
                let mut retry_tx = self.begin_service_tx().await?;
                let row = sqlx::query(
                    "SELECT id, email, phone, password_hash, role, is_premium, created_at, updated_at FROM public.users WHERE phone = $1",
                )
                .bind(cleaned_phone)
                .fetch_optional(&mut *retry_tx)
                .await?
                .ok_or(StoreError::ProfileNotFound)?;
                retry_tx.commit().await?;
                Ok(map_user_row(&row))
            }
            Err(other) => Err(other),
        }
    }

    pub async fn set_user_role_and_premium_for_test(
        &self,
        user_id: Uuid,
        role: &str,
        is_premium: bool,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin_role_tx(Some(user_id), "SUPER_ADMIN").await?;
        sqlx::query(
            "UPDATE public.users SET role = $2, is_premium = $3, updated_at = now() WHERE id = $1",
        )
        .bind(user_id)
        .bind(role)
        .bind(is_premium)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE public.profiles SET role = $2, is_premium = $3, updated_at = now() WHERE id = $1")
            .bind(user_id)
            .bind(role)
            .bind(is_premium)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete_user(&self, user_id: Uuid) -> Result<bool, StoreError> {
        let mut tx = self.begin_user_tx(user_id).await?;
        sqlx::query("DELETE FROM public.username_reservations WHERE original_user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        let res = sqlx::query("DELETE FROM public.users WHERE id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn get_profile(&self, user_id: Uuid) -> Result<Option<ProfileRecord>, StoreError> {
        let mut tx = self.begin_user_tx(user_id).await?;
        let row = sqlx::query(
            r#"
            SELECT id, display_name, user_mode, gender_mode, pronoun, custom_pronoun,
                   body_relevant_mode, support_relationship, consent_confirmed, religion,
                   country, region, city, location_privacy_mode, selected_conditions,
                   behaviour_focuses, average_cycle_length, average_period_length,
                   ai_messages_used_this_month, ai_current_month, username,
                   username_normalized, username_updated_at, avatar, bio, created_at, updated_at
            FROM public.profiles
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(row.map(|r| map_profile_row(&r)))
    }

    pub async fn save_profile(&self, p: &ProfileRecord) -> Result<ProfileRecord, StoreError> {
        let now = Utc::now();
        let mut tx = self.begin_user_tx(p.id).await?;
        let row = sqlx::query(
            r#"
            UPDATE public.profiles
            SET display_name = $2,
                user_mode = $3,
                gender_mode = $4,
                pronoun = $5,
                custom_pronoun = $6,
                body_relevant_mode = $7,
                support_relationship = $8,
                consent_confirmed = $9,
                religion = $10,
                country = $11,
                region = $12,
                city = $13,
                location_privacy_mode = $14,
                selected_conditions = $15,
                behaviour_focuses = $16,
                average_cycle_length = $17,
                average_period_length = $18,
                ai_messages_used_this_month = $19,
                ai_current_month = $20,
                avatar = $21,
                bio = $22,
                updated_at = $23
            WHERE id = $1
            RETURNING id, display_name, user_mode, gender_mode, pronoun, custom_pronoun,
                      body_relevant_mode, support_relationship, consent_confirmed, religion,
                      country, region, city, location_privacy_mode, selected_conditions,
                      behaviour_focuses, average_cycle_length, average_period_length,
                      ai_messages_used_this_month, ai_current_month, username,
                      username_normalized, username_updated_at, avatar, bio, created_at, updated_at
            "#,
        )
        .bind(p.id)
        .bind(&p.display_name)
        .bind(&p.user_mode)
        .bind(&p.gender_mode)
        .bind(&p.pronoun)
        .bind(&p.custom_pronoun)
        .bind(&p.body_relevant_mode)
        .bind(&p.support_relationship)
        .bind(p.consent_confirmed)
        .bind(&p.religion)
        .bind(&p.country)
        .bind(&p.region)
        .bind(&p.city)
        .bind(&p.location_privacy_mode)
        .bind(&p.selected_conditions)
        .bind(&p.behaviour_focuses)
        .bind(p.average_cycle_length)
        .bind(p.average_period_length)
        .bind(p.ai_messages_used_this_month)
        .bind(&p.ai_current_month)
        .bind(&p.avatar)
        .bind(&p.bio)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::ProfileNotFound)?;

        tx.commit().await?;
        Ok(map_profile_row(&row))
    }

    pub async fn increment_ai_usage(
        &self,
        user_id: Uuid,
        current_month: &str,
        limit: i32,
    ) -> Result<Option<i32>, StoreError> {
        let mut tx = self.begin_user_tx(user_id).await?;
        let row = sqlx::query(
            r#"
            UPDATE public.profiles
            SET ai_messages_used_this_month = CASE
                    WHEN ai_current_month = $2 THEN ai_messages_used_this_month + 1
                    ELSE 1
                END,
                ai_current_month = $2,
                updated_at = now()
            WHERE id = $1
              AND (ai_current_month <> $2 OR ai_messages_used_this_month < $3)
            RETURNING ai_messages_used_this_month
            "#,
        )
        .bind(user_id)
        .bind(current_month)
        .bind(limit)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(row.map(|r| r.get("ai_messages_used_this_month")))
    }

    pub async fn claim_username(
        &self,
        user_id: Uuid,
        raw_username: &str,
        normalized: &str,
        enable_cooldown: bool,
    ) -> Result<(), StoreError> {
        let mut tx: Transaction<'_, Postgres> = self.begin_user_service_tx(user_id).await?;
        let now = Utc::now();

        // Lock caller's profile row
        let caller = sqlx::query(
            "SELECT username_normalized, username_updated_at FROM public.profiles WHERE id = $1 FOR UPDATE",
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::UsernameNotAvailable)?;

        let old_norm: Option<String> = caller.get("username_normalized");
        let last_updated: Option<DateTime<Utc>> = caller.get("username_updated_at");

        // 1. Check active owner
        if let Some(owner_row) =
            sqlx::query("SELECT id FROM public.profiles WHERE username_normalized = $1")
                .bind(normalized)
                .fetch_optional(&mut *tx)
                .await?
        {
            let owner_id: Uuid = owner_row.get("id");
            if owner_id != user_id {
                return Err(StoreError::UsernameNotAvailable);
            }
        }

        // 2. Check 30-day reassignment reservation
        if let Some(res_row) = sqlx::query(
            "SELECT original_user_id, reserved_until FROM public.username_reservations WHERE username_normalized = $1",
        )
        .bind(normalized)
        .fetch_optional(&mut *tx)
        .await?
        {
            let orig_user: Uuid = res_row.get("original_user_id");
            let reserved_until: DateTime<Utc> = res_row.get("reserved_until");
            if reserved_until > now && orig_user != user_id {
                return Err(StoreError::UsernameNotAvailable);
            }
        }

        // 3. Cooldown + 30-day reservation of previous username when switching
        if let Some(prev) = &old_norm {
            if prev != normalized {
                if enable_cooldown {
                    if let Some(prev_ts) = last_updated {
                        if now.signed_duration_since(prev_ts) < ChronoDuration::days(14) {
                            return Err(StoreError::UsernameChangeLimited);
                        }
                    }
                }

                let reserved_until = now + ChronoDuration::days(30);
                sqlx::query(
                    r#"
                    INSERT INTO public.username_reservations (username_normalized, original_user_id, reserved_until, created_at)
                    VALUES ($1, $2, $3, $4)
                    ON CONFLICT (username_normalized) DO UPDATE
                    SET original_user_id = EXCLUDED.original_user_id,
                        reserved_until = EXCLUDED.reserved_until,
                        created_at = EXCLUDED.created_at
                    "#,
                )
                .bind(prev)
                .bind(user_id)
                .bind(reserved_until)
                .bind(now)
                .execute(&mut *tx)
                .await?;
            }
        }

        // 4. Clear any reservation on the newly claimed username and assign atomically
        sqlx::query("DELETE FROM public.username_reservations WHERE username_normalized = $1")
            .bind(normalized)
            .execute(&mut *tx)
            .await?;

        let update_res = sqlx::query(
            r#"
            UPDATE public.profiles
            SET username = $2,
                username_normalized = $3,
                username_updated_at = $4,
                updated_at = $4
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .bind(raw_username)
        .bind(normalized)
        .bind(now)
        .execute(&mut *tx)
        .await;

        if let Err(err) = update_res {
            if let sqlx::Error::Database(db_err) = &err {
                if db_err.code().as_deref() == Some("23505") {
                    return Err(StoreError::UsernameNotAvailable);
                }
            }
            return Err(StoreError::Sqlx(err));
        }

        tx.commit().await?;
        Ok(())
    }

    pub async fn is_username_available(
        &self,
        normalized: &str,
        requesting_user_id: Option<Uuid>,
    ) -> Result<bool, StoreError> {
        let mut tx = self.begin_service_tx().await?;
        if let Some(row) =
            sqlx::query("SELECT id FROM public.profiles WHERE username_normalized = $1")
                .bind(normalized)
                .fetch_optional(&mut *tx)
                .await?
        {
            let owner_id: Uuid = row.get("id");
            if Some(owner_id) != requesting_user_id {
                tx.commit().await?;
                return Ok(false);
            }
        }

        if let Some(res_row) = sqlx::query(
            "SELECT original_user_id, reserved_until FROM public.username_reservations WHERE username_normalized = $1",
        )
        .bind(normalized)
        .fetch_optional(&mut *tx)
        .await?
        {
            let orig_user: Uuid = res_row.get("original_user_id");
            let reserved_until: DateTime<Utc> = res_row.get("reserved_until");
            if reserved_until > Utc::now() && Some(orig_user) != requesting_user_id {
                tx.commit().await?;
                return Ok(false);
            }
        }

        tx.commit().await?;
        Ok(true)
    }

    pub async fn get_public_profile_by_username(
        &self,
        raw_or_normalized: &str,
    ) -> Result<Option<PublicProfileView>, StoreError> {
        let normalized = normalize_username(raw_or_normalized);
        let mut tx = self.begin_service_tx().await?;
        let row = sqlx::query(
            r#"
            SELECT username, display_name, avatar, bio
            FROM public.profiles
            WHERE username_normalized = $1 AND username IS NOT NULL
            "#,
        )
        .bind(normalized)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;

        Ok(row.map(|r| PublicProfileView {
            username: r.get("username"),
            display_name: r.get("display_name"),
            avatar: r.get("avatar"),
            public_bio: r.get("bio"),
        }))
    }

    // --- PERIOD LOGS ---

    pub async fn create_period_log(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: Option<NaiveDate>,
        flow_level: &str,
        symptoms: &[String],
        notes_encrypted: Option<&str>,
    ) -> Result<PeriodLogRecord, StoreError> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let sealed_note = self.seal_note(user_id, id, "period_notes", notes_encrypted)?;
        let mut tx = self.begin_user_tx(user_id).await?;
        let row = sqlx::query(
            r#"
            INSERT INTO public.period_logs (id, user_id, start_date, end_date, flow_level, symptoms, notes_encrypted, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8)
            RETURNING id, user_id, start_date, end_date, flow_level, symptoms, notes_encrypted, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .bind(flow_level)
        .bind(symptoms)
        .bind(sealed_note.as_deref())
        .bind(now)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut record = map_period_row(&row);
        record.notes_encrypted = self.open_note(user_id, id, "period_notes", record.notes_encrypted)?;
        Ok(record)
    }

    pub async fn get_period_logs_by_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PeriodLogRecord>, StoreError> {
        let mut tx = self.begin_user_tx(user_id).await?;
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, start_date, end_date, flow_level, symptoms, notes_encrypted, created_at, updated_at
            FROM public.period_logs
            WHERE user_id = $1
            ORDER BY start_date DESC, created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        rows.iter().map(|row| {
            let mut record = map_period_row(row);
            record.notes_encrypted = self.open_note(user_id, record.id, "period_notes", record.notes_encrypted)?;
            Ok(record)
        }).collect()
    }

    pub async fn get_period_log_owner(&self, id: Uuid) -> Result<Option<Uuid>, StoreError> {
        let row = sqlx::query("SELECT public.lookup_period_log_owner($1) AS owner_id")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        Ok(row.get("owner_id"))
    }

    pub async fn delete_period_log(&self, id: Uuid, user_id: Uuid) -> Result<bool, StoreError> {
        let mut tx = self.begin_user_tx(user_id).await?;
        let res = sqlx::query("DELETE FROM public.period_logs WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(res.rows_affected() > 0)
    }

    // --- BEHAVIOUR / MOOD LOGS ---

    #[allow(clippy::too_many_arguments)]
    pub async fn create_behaviour_log(
        &self,
        user_id: Uuid,
        log_date: NaiveDate,
        mood: &str,
        stress_level: i32,
        anxiety_level: i32,
        sleep_hours: f64,
        sleep_quality: i32,
        pain_level: i32,
        energy_level: i32,
        hydration_level: &str,
        flow_level: Option<&str>,
        symptoms: &[String],
        notes_encrypted: Option<&str>,
        crisis_flag: bool,
        flags: &[String],
    ) -> Result<BehaviourLogRecord, StoreError> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let sealed_note = self.seal_note(user_id, id, "behaviour_notes", notes_encrypted)?;
        let mut tx = self.begin_user_tx(user_id).await?;
        let row = sqlx::query(
            r#"
            INSERT INTO public.behaviour_logs (
                id, user_id, log_date, mood, stress_level, anxiety_level, sleep_hours,
                sleep_quality, pain_level, energy_level, hydration_level, flow_level,
                symptoms, notes_encrypted, crisis_flag, flags, created_at, updated_at
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $17
            )
            RETURNING id, user_id, log_date, mood, stress_level, anxiety_level, sleep_hours,
                      sleep_quality, pain_level, energy_level, hydration_level, flow_level,
                      symptoms, notes_encrypted, crisis_flag, flags, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(log_date)
        .bind(mood)
        .bind(stress_level)
        .bind(anxiety_level)
        .bind(sleep_hours)
        .bind(sleep_quality)
        .bind(pain_level)
        .bind(energy_level)
        .bind(hydration_level)
        .bind(flow_level)
        .bind(symptoms)
        .bind(sealed_note.as_deref())
        .bind(crisis_flag)
        .bind(flags)
        .bind(now)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut record = map_behaviour_row(&row);
        record.notes_encrypted = self.open_note(user_id, id, "behaviour_notes", record.notes_encrypted)?;
        Ok(record)
    }

    pub async fn get_behaviour_logs_by_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<BehaviourLogRecord>, StoreError> {
        let mut tx = self.begin_user_tx(user_id).await?;
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, log_date, mood, stress_level, anxiety_level, sleep_hours,
                   sleep_quality, pain_level, energy_level, hydration_level, flow_level,
                   symptoms, notes_encrypted, crisis_flag, flags, created_at, updated_at
            FROM public.behaviour_logs
            WHERE user_id = $1
            ORDER BY log_date DESC, created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        rows.iter().map(|row| {
            let mut record = map_behaviour_row(row);
            record.notes_encrypted = self.open_note(user_id, record.id, "behaviour_notes", record.notes_encrypted)?;
            Ok(record)
        }).collect()
    }

    pub async fn get_behaviour_log_owner(&self, id: Uuid) -> Result<Option<Uuid>, StoreError> {
        let row = sqlx::query("SELECT public.lookup_behaviour_log_owner($1) AS owner_id")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        Ok(row.get("owner_id"))
    }

    pub async fn delete_behaviour_log(&self, id: Uuid, user_id: Uuid) -> Result<bool, StoreError> {
        let mut tx = self.begin_user_tx(user_id).await?;
        let res = sqlx::query("DELETE FROM public.behaviour_logs WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(res.rows_affected() > 0)
    }

    // --- MEDICAL JOURNAL ENTRIES ---

    #[allow(clippy::too_many_arguments)]
    pub async fn create_medical_journal(
        &self,
        user_id: Uuid,
        entry_date: NaiveDate,
        category: &str,
        title: &str,
        symptoms: &[String],
        pain_level: i32,
        mood: Option<&str>,
        flow_level: Option<&str>,
        medicines_taken: Option<&str>,
        doctor_visit: bool,
        next_appointment: Option<NaiveDate>,
        notes_encrypted: Option<&str>,
    ) -> Result<MedicalJournalRecord, StoreError> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let sealed_note = self.seal_note(user_id, id, "journal_notes", notes_encrypted)?;
        let mut tx = self.begin_user_tx(user_id).await?;
        let row = sqlx::query(
            r#"
            INSERT INTO public.medical_journal_entries (
                id, user_id, entry_date, category, title, symptoms, pain_level,
                mood, flow_level, medicines_taken, doctor_visit, next_appointment,
                notes_encrypted, created_at, updated_at
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $14
            )
            RETURNING id, user_id, entry_date, category, title, symptoms, pain_level,
                      mood, flow_level, medicines_taken, doctor_visit, next_appointment,
                      notes_encrypted, attachment_path, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(entry_date)
        .bind(category)
        .bind(title)
        .bind(symptoms)
        .bind(pain_level)
        .bind(mood)
        .bind(flow_level)
        .bind(medicines_taken)
        .bind(doctor_visit)
        .bind(next_appointment)
        .bind(sealed_note.as_deref())
        .bind(now)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut record = map_journal_row(&row);
        record.notes_encrypted = self.open_note(user_id, id, "journal_notes", record.notes_encrypted)?;
        Ok(record)
    }

    pub async fn get_medical_journals_by_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<MedicalJournalRecord>, StoreError> {
        let mut tx = self.begin_user_tx(user_id).await?;
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, entry_date, category, title, symptoms, pain_level,
                   mood, flow_level, medicines_taken, doctor_visit, next_appointment,
                   notes_encrypted, attachment_path, created_at, updated_at
            FROM public.medical_journal_entries
            WHERE user_id = $1
            ORDER BY entry_date DESC, created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        rows.iter().map(|row| {
            let mut record = map_journal_row(row);
            record.notes_encrypted = self.open_note(user_id, record.id, "journal_notes", record.notes_encrypted)?;
            Ok(record)
        }).collect()
    }

    pub async fn get_medical_journal_owner(&self, id: Uuid) -> Result<Option<Uuid>, StoreError> {
        let row = sqlx::query("SELECT public.lookup_medical_journal_owner($1) AS owner_id")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        Ok(row.get("owner_id"))
    }

    pub async fn delete_medical_journal(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<bool, StoreError> {
        let mut tx = self.begin_user_tx(user_id).await?;
        let res = sqlx::query(
            "DELETE FROM public.medical_journal_entries WHERE id = $1 AND user_id = $2",
        )
        .bind(id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(res.rows_affected() > 0)
    }

    // --- OTP RECORDS (ATOMIC ROW-LOCKED VERIFICATION & CONSUMPTION) ---

    pub async fn save_otp(
        &self,
        hashed_identifier: &str,
        code_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin_service_tx().await?;
        sqlx::query("DELETE FROM public.otp_records WHERE expires_at <= now()")
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            r#"
            INSERT INTO public.otp_records (hashed_identifier, code_hash, attempts, expires_at, created_at)
            VALUES ($1, $2, 0, $3, now())
            ON CONFLICT (hashed_identifier) DO UPDATE
            SET code_hash = EXCLUDED.code_hash,
                attempts = 0,
                expires_at = EXCLUDED.expires_at,
                created_at = now()
            "#,
        )
        .bind(hashed_identifier)
        .bind(code_hash)
        .bind(expires_at)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn verify_and_consume_otp(
        &self,
        hashed_identifier: &str,
        input_code_hash: &str,
    ) -> Result<OtpVerifyOutcome, StoreError> {
        let mut tx = self.begin_service_tx().await?;
        let now = Utc::now();

        sqlx::query(
            "DELETE FROM public.otp_records WHERE expires_at <= $1 AND hashed_identifier <> $2",
        )
        .bind(now)
        .bind(hashed_identifier)
        .execute(&mut *tx)
        .await?;

        let Some(row) = sqlx::query(
            "SELECT code_hash, attempts, expires_at FROM public.otp_records WHERE hashed_identifier = $1 FOR UPDATE",
        )
        .bind(hashed_identifier)
        .fetch_optional(&mut *tx)
        .await?
        else {
            tx.commit().await?;
            return Ok(OtpVerifyOutcome::ExpiredOrNotFound);
        };

        let stored_hash: String = row.get("code_hash");
        let attempts: i32 = row.get("attempts");
        let expires_at: DateTime<Utc> = row.get("expires_at");

        if expires_at <= now {
            sqlx::query("DELETE FROM public.otp_records WHERE hashed_identifier = $1")
                .bind(hashed_identifier)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            return Ok(OtpVerifyOutcome::ExpiredOrNotFound);
        }

        if attempts >= 5 {
            sqlx::query("DELETE FROM public.otp_records WHERE hashed_identifier = $1")
                .bind(hashed_identifier)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            return Ok(OtpVerifyOutcome::TooManyAttempts);
        }

        if !safe_timing_compare(&stored_hash, input_code_hash) {
            let next_attempt = attempts + 1;
            if next_attempt >= 5 {
                sqlx::query("DELETE FROM public.otp_records WHERE hashed_identifier = $1")
                    .bind(hashed_identifier)
                    .execute(&mut *tx)
                    .await?;
            } else {
                sqlx::query(
                    "UPDATE public.otp_records SET attempts = $2 WHERE hashed_identifier = $1",
                )
                .bind(hashed_identifier)
                .bind(next_attempt)
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
            return Ok(OtpVerifyOutcome::Mismatch {
                attempt: next_attempt,
            });
        }

        sqlx::query("DELETE FROM public.otp_records WHERE hashed_identifier = $1")
            .bind(hashed_identifier)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(OtpVerifyOutcome::Verified)
    }

    // --- UPLOAD RECORDS ---

    pub async fn save_upload_record(
        &self,
        user_id: Uuid,
        safe_key: &str,
        detected_mime: &str,
        size_bytes: i64,
    ) -> Result<Uuid, StoreError> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let expires_at = now + ChronoDuration::days(7);
        let mut tx = self.begin_user_tx(user_id).await?;
        sqlx::query(
            r#"
            INSERT INTO public.upload_records (id, user_id, safe_key, detected_mime, size_bytes, status, created_at, expires_at)
            VALUES ($1, $2, $3, $4, $5, 'CONFIRMED', $6, $7)
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(safe_key)
        .bind(detected_mime)
        .bind(size_bytes)
        .bind(now)
        .bind(expires_at)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    // --- APPEND-ONLY AUDIT LOGS ---

    pub async fn record_audit(&self, event: NewAuditEvent) -> Result<(), StoreError> {
        let safe_meta = sanitize_audit_metadata(&event.metadata, 0);
        let actor_role = if event.user_id.is_some() {
            "USER"
        } else {
            "SYSTEM"
        };
        sqlx::query(
            r#"
            INSERT INTO public.audit_logs (
                id, actor_id, actor_role, action, resource_type, resource_id,
                request_id, result, reason_code, metadata, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, now())
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(event.user_id)
        .bind(actor_role)
        .bind(&event.event_type)
        .bind(&event.resource_type)
        .bind(&event.resource_id)
        .bind(&event.request_id)
        .bind(event.result)
        .bind(&event.reason_code)
        .bind(safe_meta)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_audit_logs(
        &self,
        caller_id: Option<Uuid>,
        caller_role: &str,
    ) -> Result<(usize, Vec<AuditEventResponse>), StoreError> {
        let mut tx = self.begin_role_tx(caller_id, caller_role).await?;
        let count_row = sqlx::query("SELECT count(*)::bigint AS total FROM public.audit_logs")
            .fetch_one(&mut *tx)
            .await?;
        let total: i64 = count_row.get("total");

        let rows = sqlx::query(
            r#"
            SELECT id, actor_id, action, resource_type, resource_id, request_id, result, reason_code, metadata, created_at
            FROM (
                SELECT id, actor_id, action, resource_type, resource_id, request_id, result, reason_code, metadata, created_at
                FROM public.audit_logs
                ORDER BY created_at DESC
                LIMIT 100
            ) recent
            ORDER BY created_at ASC
            "#,
        )
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let logs = rows
            .into_iter()
            .map(|r| {
                let ts: DateTime<Utc> = r.get("created_at");
                let res: Option<String> = r.get("result");
                AuditEventResponse {
                    id: r.get("id"),
                    event_type: r.get("action"),
                    user_id: r.get("actor_id"),
                    request_id: r.get("request_id"),
                    resource_type: Some(r.get("resource_type")),
                    resource_id: r.get("resource_id"),
                    result: res.unwrap_or_else(|| "success".to_string()),
                    reason_code: r.get("reason_code"),
                    timestamp: fmt_ts(ts),
                    metadata: r.get("metadata"),
                }
            })
            .collect();

        Ok((total.max(0) as usize, logs))
    }
}

fn map_user_row(r: &sqlx::postgres::PgRow) -> UserRecord {
    let created: DateTime<Utc> = r.get("created_at");
    let updated: DateTime<Utc> = r.get("updated_at");
    UserRecord {
        id: r.get("id"),
        email: r.get("email"),
        phone: r.get("phone"),
        password_hash: r.get("password_hash"),
        role: r.get("role"),
        is_premium: r.get("is_premium"),
        created_at: fmt_ts(created),
        updated_at: fmt_ts(updated),
    }
}

fn map_profile_row(r: &sqlx::postgres::PgRow) -> ProfileRecord {
    let created: DateTime<Utc> = r.get("created_at");
    let updated: DateTime<Utc> = r.get("updated_at");
    let uname_updated: Option<DateTime<Utc>> = r.get("username_updated_at");
    ProfileRecord {
        id: r.get("id"),
        display_name: r.get("display_name"),
        user_mode: r.get("user_mode"),
        gender_mode: r.get("gender_mode"),
        pronoun: r.get("pronoun"),
        custom_pronoun: r.get("custom_pronoun"),
        body_relevant_mode: r.get("body_relevant_mode"),
        support_relationship: r.get("support_relationship"),
        consent_confirmed: r.get("consent_confirmed"),
        religion: r.get("religion"),
        country: r.get("country"),
        region: r.get("region"),
        city: r.get("city"),
        location_privacy_mode: r.get("location_privacy_mode"),
        selected_conditions: r.get("selected_conditions"),
        behaviour_focuses: r.get("behaviour_focuses"),
        average_cycle_length: r.get("average_cycle_length"),
        average_period_length: r.get("average_period_length"),
        ai_messages_used_this_month: r.get("ai_messages_used_this_month"),
        ai_current_month: r.get("ai_current_month"),
        username: r.get("username"),
        username_normalized: r.get("username_normalized"),
        username_updated_at: uname_updated.map(fmt_ts),
        avatar: r.get("avatar"),
        bio: r.get("bio"),
        created_at: fmt_ts(created),
        updated_at: fmt_ts(updated),
    }
}

fn map_period_row(r: &sqlx::postgres::PgRow) -> PeriodLogRecord {
    let start: NaiveDate = r.get("start_date");
    let end: Option<NaiveDate> = r.get("end_date");
    let created: DateTime<Utc> = r.get("created_at");
    let updated: DateTime<Utc> = r.get("updated_at");
    PeriodLogRecord {
        id: r.get("id"),
        user_id: r.get("user_id"),
        start_date: start.format("%Y-%m-%d").to_string(),
        end_date: end.map(|d| d.format("%Y-%m-%d").to_string()),
        flow_level: r.get("flow_level"),
        symptoms: r.get("symptoms"),
        notes_encrypted: r.get("notes_encrypted"),
        created_at: fmt_ts(created),
        updated_at: fmt_ts(updated),
    }
}

fn map_behaviour_row(r: &sqlx::postgres::PgRow) -> BehaviourLogRecord {
    let log_date: NaiveDate = r.get("log_date");
    let created: DateTime<Utc> = r.get("created_at");
    let updated: DateTime<Utc> = r.get("updated_at");
    BehaviourLogRecord {
        id: r.get("id"),
        user_id: r.get("user_id"),
        log_date: log_date.format("%Y-%m-%d").to_string(),
        mood: r.get("mood"),
        stress_level: r.get("stress_level"),
        anxiety_level: r.get("anxiety_level"),
        sleep_hours: r.get("sleep_hours"),
        sleep_quality: r.get("sleep_quality"),
        pain_level: r.get("pain_level"),
        energy_level: r.get("energy_level"),
        hydration_level: r.get("hydration_level"),
        flow_level: r.get("flow_level"),
        symptoms: r.get("symptoms"),
        notes_encrypted: r.get("notes_encrypted"),
        crisis_flag: r.get("crisis_flag"),
        flags: r.get("flags"),
        created_at: fmt_ts(created),
        updated_at: fmt_ts(updated),
    }
}

fn map_journal_row(r: &sqlx::postgres::PgRow) -> MedicalJournalRecord {
    let entry_date: NaiveDate = r.get("entry_date");
    let next_appt: Option<NaiveDate> = r.get("next_appointment");
    let created: DateTime<Utc> = r.get("created_at");
    let updated: DateTime<Utc> = r.get("updated_at");
    MedicalJournalRecord {
        id: r.get("id"),
        user_id: r.get("user_id"),
        entry_date: entry_date.format("%Y-%m-%d").to_string(),
        category: r.get("category"),
        title: r.get("title"),
        symptoms: r.get("symptoms"),
        pain_level: r.get("pain_level"),
        mood: r.get("mood"),
        flow_level: r.get("flow_level"),
        medicines_taken: r.get("medicines_taken"),
        doctor_visit: r.get("doctor_visit"),
        next_appointment: next_appt.map(|d| d.format("%Y-%m-%d").to_string()),
        notes_encrypted: r.get("notes_encrypted"),
        attachment_path: r.get("attachment_path"),
        created_at: fmt_ts(created),
        updated_at: fmt_ts(updated),
    }
}
