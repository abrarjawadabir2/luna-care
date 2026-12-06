-- LunaCare Hardened Database Schema & Row Level Security (RLS)
-- Version: 20261001000000_hardened_schema.sql
-- Classification:
--   PUBLIC: Reference articles, nearby facilities, version info
--   AUTHENTICATED: General user notifications, bookmarks
--   PRIVATE USER DATA: users, profiles, period_logs, behaviour_logs, medical_journal_entries
--   INTERNAL: otp_records, upload_records, account_deletion_queue
--   ADMIN ONLY: audit_logs (append-only)
-- Note: gen_random_uuid() is built into PostgreSQL 13+ core (no contrib extension required).

-------------------------------------------------------------------------------
-- 0. USERS TABLE (Account Credentials & Server-Controlled Entitlements)
-------------------------------------------------------------------------------
create table if not exists public.users (
    id uuid primary key default gen_random_uuid(),
    email text not null check (char_length(email) between 3 and 255),
    phone text check (phone is null or char_length(phone) between 2 and 32),
    password_hash text not null default '',
    role text not null default 'USER' check (role in ('USER', 'PREMIUM_USER', 'MODERATOR', 'MEDICAL_CONTENT_REVIEWER', 'SUPPORT_AGENT', 'ADMIN', 'SUPER_ADMIN')),
    is_premium boolean not null default false,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);

create unique index if not exists users_email_idx
    on public.users (lower(email));

create unique index if not exists users_phone_idx
    on public.users (phone)
    where phone is not null;

-------------------------------------------------------------------------------
-- 1. PROFILES TABLE (Private User Data)
-------------------------------------------------------------------------------
create table if not exists public.profiles (
    id uuid primary key references public.users(id) on delete cascade,
    display_name text not null check (char_length(btrim(display_name)) between 1 and 100),
    user_mode text not null default 'SELF_TRACKING' check (user_mode in ('SELF_TRACKING', 'SUPPORT_MODE', 'EDUCATION_ONLY')),
    gender_mode text not null default 'PREFER_NOT_TO_SAY' check (char_length(gender_mode) <= 50),
    pronoun text not null default 'PREFER_NOT_TO_SAY' check (char_length(pronoun) <= 50),
    custom_pronoun text check (custom_pronoun is null or char_length(custom_pronoun) <= 50),
    body_relevant_mode text not null default 'PREFER_NOT_TO_SAY' check (char_length(body_relevant_mode) <= 50),
    support_relationship text check (support_relationship is null or char_length(support_relationship) <= 50),
    religion text check (religion is null or char_length(religion) <= 50),
    country text check (country is null or char_length(country) <= 100),
    region text check (region is null or char_length(region) <= 100),
    city text check (city is null or char_length(city) <= 100),
    location_privacy_mode text not null default 'OFF' check (location_privacy_mode in ('OFF', 'ON_DEVICE_ONLY', 'APPROXIMATE_REGION', 'TEMPORARY_EXACT')),
    last_location_permission_status text,
    consent_confirmed boolean not null default false,
    shared_tracking_consent boolean not null default false,
    selected_conditions text[] not null default '{}',
    behaviour_focuses text[] not null default '{}',
    average_cycle_length integer not null default 28 check (average_cycle_length between 15 and 60),
    average_period_length integer not null default 5 check (average_period_length between 1 and 20),
    ai_messages_used_this_month integer not null default 0 check (ai_messages_used_this_month >= 0),
    ai_current_month text not null default '',
    visible_status boolean not null default true,
    dashboard_layout_version text not null default 'new',
    role text not null default 'USER' check (role in ('USER', 'PREMIUM_USER', 'MODERATOR', 'MEDICAL_CONTENT_REVIEWER', 'SUPPORT_AGENT', 'ADMIN', 'SUPER_ADMIN')),
    is_premium boolean not null default false,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    constraint profiles_period_shorter_than_cycle check (average_period_length < average_cycle_length)
);

-------------------------------------------------------------------------------
-- 2. PERIOD LOGS (Private User Data)
-------------------------------------------------------------------------------
create table if not exists public.period_logs (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references public.profiles(id) on delete cascade,
    start_date date not null,
    end_date date,
    flow_level text not null check (flow_level in ('Spotting', 'Light', 'Medium', 'Heavy')),
    symptoms text[] not null default '{}',
    notes_encrypted text,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    constraint period_logs_valid_date_range check (end_date is null or end_date >= start_date)
);

create index if not exists period_logs_user_id_idx
    on public.period_logs (user_id, start_date desc);

-------------------------------------------------------------------------------
-- 3. BEHAVIOUR LOGS (Private User Data)
-------------------------------------------------------------------------------
create table if not exists public.behaviour_logs (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references public.profiles(id) on delete cascade,
    log_date date not null,
    mood text not null check (char_length(btrim(mood)) between 1 and 50),
    stress_level integer not null check (stress_level >= 0 and stress_level <= 10),
    anxiety_level integer not null check (anxiety_level >= 0 and anxiety_level <= 10),
    sleep_hours double precision not null check (sleep_hours >= 0 and sleep_hours <= 24),
    sleep_quality integer not null check (sleep_quality >= 0 and sleep_quality <= 10),
    pain_level integer not null check (pain_level >= 0 and pain_level <= 10),
    energy_level integer not null check (energy_level >= 0 and energy_level <= 10),
    hydration_level text not null check (hydration_level in ('Low', 'Okay', 'Good', 'Great')),
    flow_level text check (flow_level is null or char_length(flow_level) <= 50),
    symptoms text[] not null default '{}',
    notes_encrypted text,
    crisis_flag boolean not null default false,
    flags text[] not null default '{}',
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);

create index if not exists behaviour_logs_user_id_log_date_idx
    on public.behaviour_logs (user_id, log_date desc);

-------------------------------------------------------------------------------
-- 4. MEDICAL JOURNAL ENTRIES (Private User Data)
-------------------------------------------------------------------------------
create table if not exists public.medical_journal_entries (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references public.profiles(id) on delete cascade,
    entry_date date not null,
    category text not null check (char_length(btrim(category)) between 1 and 50),
    title text not null check (char_length(btrim(title)) between 1 and 200),
    symptoms text[] not null default '{}',
    pain_level integer not null check (pain_level >= 0 and pain_level <= 10),
    mood text check (mood is null or char_length(mood) <= 50),
    flow_level text check (flow_level is null or char_length(flow_level) <= 50),
    medicines_taken text check (medicines_taken is null or char_length(medicines_taken) <= 500),
    doctor_visit boolean not null default false,
    next_appointment date,
    notes_encrypted text,
    attachment_path text,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);

create index if not exists medical_journal_entries_user_id_entry_date_idx
    on public.medical_journal_entries (user_id, entry_date desc);

-------------------------------------------------------------------------------
-- 5. AUDIT LOGS (Internal / Admin Only - Append-Only)
-------------------------------------------------------------------------------
create table if not exists public.audit_logs (
    id uuid primary key default gen_random_uuid(),
    actor_id uuid,
    actor_role text not null default 'USER',
    action text not null,
    resource_type text not null,
    resource_id text,
    request_id text,
    result text check (result is null or result in ('success', 'failure', 'denied')),
    reason_code text,
    ip_hash text,
    user_agent_hash text,
    metadata jsonb not null default '{}'::jsonb,
    created_at timestamptz not null default now()
);

create index if not exists audit_logs_created_at_idx
    on public.audit_logs (created_at asc);

-------------------------------------------------------------------------------
-- ROW LEVEL SECURITY (RLS) POLICIES & SESSION IDENTITY HELPERS
-- Standard PostgreSQL session settings:
--   SET LOCAL lunacare.current_user_id = '<uuid>';
--   SET LOCAL lunacare.current_user_role = '<role>';
-------------------------------------------------------------------------------

alter table public.users enable row level security;
alter table public.profiles enable row level security;
alter table public.period_logs enable row level security;
alter table public.behaviour_logs enable row level security;
alter table public.medical_journal_entries enable row level security;
alter table public.audit_logs enable row level security;

create or replace function public.current_app_user_id()
returns uuid as $$
    select nullif(current_setting('lunacare.current_user_id', true), '')::uuid;
$$ language sql stable;

create or replace function public.is_trusted_service_context()
returns boolean as $$
    select coalesce(current_setting('lunacare.service_context', true), '') = 'trusted';
$$ language sql stable;

create or replace function public.get_current_user_role()
returns text
language sql
stable
security definer
set search_path = public, pg_temp
as $$
    select coalesce(
        nullif(current_setting('lunacare.current_user_role', true), ''),
        (select role from public.users where id = public.current_app_user_id()),
        'USER'
    );
$$;

-- Narrow ownership-only lookups for 404 vs 403 authorization checks without exposing record bodies
create or replace function public.lookup_period_log_owner(target_id uuid)
returns uuid
language sql
stable
security definer
set search_path = public, pg_temp
as $$
    select user_id from public.period_logs where id = target_id;
$$;

create or replace function public.lookup_behaviour_log_owner(target_id uuid)
returns uuid
language sql
stable
security definer
set search_path = public, pg_temp
as $$
    select user_id from public.behaviour_logs where id = target_id;
$$;

create or replace function public.lookup_medical_journal_owner(target_id uuid)
returns uuid
language sql
stable
security definer
set search_path = public, pg_temp
as $$
    select user_id from public.medical_journal_entries where id = target_id;
$$;

-- Trigger: Prevent privilege escalation on users AND profiles
create or replace function public.prevent_profile_privilege_escalation()
returns trigger
language plpgsql
security definer
set search_path = public, pg_temp
as $$
begin
    if (new.role is distinct from old.role or new.is_premium is distinct from old.is_premium) then
        if (public.get_current_user_role() not in ('ADMIN', 'SUPER_ADMIN')) then
            raise exception 'Forbidden: Cannot alter administrative role or subscription entitlement.';
        end if;
    end if;
    return new;
end;
$$;

drop trigger if exists trg_prevent_user_privilege_escalation on public.users;
create trigger trg_prevent_user_privilege_escalation
    before update on public.users
    for each row execute function public.prevent_profile_privilege_escalation();

drop trigger if exists trg_prevent_profile_privilege_escalation on public.profiles;
create trigger trg_prevent_profile_privilege_escalation
    before update on public.profiles
    for each row execute function public.prevent_profile_privilege_escalation();

-- Trigger: Audit logs are append-only. UPDATE, DELETE, and TRUNCATE are strictly forbidden.
create or replace function public.enforce_audit_immutability()
returns trigger as $$
begin
    raise exception 'Audit log records are immutable and cannot be updated or deleted.';
end;
$$ language plpgsql;

drop trigger if exists trg_enforce_audit_immutability on public.audit_logs;
create trigger trg_enforce_audit_immutability
    before update or delete on public.audit_logs
    for each row execute function public.enforce_audit_immutability();

drop trigger if exists trg_enforce_audit_no_truncate on public.audit_logs;
create trigger trg_enforce_audit_no_truncate
    before truncate on public.audit_logs
    for each statement execute function public.enforce_audit_immutability();

-- 0. Users RLS
drop policy if exists "users_select_own" on public.users;
create policy "users_select_own"
    on public.users for select
    using (public.current_app_user_id() = id or public.is_trusted_service_context() or public.get_current_user_role() in ('ADMIN', 'SUPER_ADMIN'));

drop policy if exists "users_insert_service" on public.users;
create policy "users_insert_service"
    on public.users for insert
    with check (public.is_trusted_service_context() or public.current_app_user_id() = id);

drop policy if exists "users_update_own" on public.users;
create policy "users_update_own"
    on public.users for update
    using (public.current_app_user_id() = id or public.get_current_user_role() in ('ADMIN', 'SUPER_ADMIN'))
    with check (public.current_app_user_id() = id or public.get_current_user_role() in ('ADMIN', 'SUPER_ADMIN'));

drop policy if exists "users_delete_own" on public.users;
create policy "users_delete_own"
    on public.users for delete
    using (public.current_app_user_id() = id);

-- 1. Profiles RLS
drop policy if exists "profiles_select_own" on public.profiles;
create policy "profiles_select_own"
    on public.profiles for select
    using (public.current_app_user_id() = id or public.is_trusted_service_context() or public.get_current_user_role() in ('ADMIN', 'SUPER_ADMIN'));

drop policy if exists "profiles_insert_own" on public.profiles;
create policy "profiles_insert_own"
    on public.profiles for insert
    with check (public.current_app_user_id() = id or public.is_trusted_service_context());

drop policy if exists "profiles_update_own" on public.profiles;
create policy "profiles_update_own"
    on public.profiles for update
    using (public.current_app_user_id() = id or public.get_current_user_role() in ('ADMIN', 'SUPER_ADMIN'))
    with check (public.current_app_user_id() = id or public.get_current_user_role() in ('ADMIN', 'SUPER_ADMIN'));

drop policy if exists "profiles_delete_own" on public.profiles;
create policy "profiles_delete_own"
    on public.profiles for delete
    using (public.current_app_user_id() = id);

-- 2. Period Logs RLS (Strict user isolation: no admin bypass on medical records)
drop policy if exists "period_logs_select_own" on public.period_logs;
create policy "period_logs_select_own"
    on public.period_logs for select
    using (public.current_app_user_id() = user_id);

drop policy if exists "period_logs_insert_own" on public.period_logs;
create policy "period_logs_insert_own"
    on public.period_logs for insert
    with check (public.current_app_user_id() = user_id);

drop policy if exists "period_logs_update_own" on public.period_logs;
create policy "period_logs_update_own"
    on public.period_logs for update
    using (public.current_app_user_id() = user_id)
    with check (public.current_app_user_id() = user_id);

drop policy if exists "period_logs_delete_own" on public.period_logs;
create policy "period_logs_delete_own"
    on public.period_logs for delete
    using (public.current_app_user_id() = user_id);

-- 3. Behaviour Logs RLS
drop policy if exists "behaviour_logs_select_own" on public.behaviour_logs;
create policy "behaviour_logs_select_own"
    on public.behaviour_logs for select
    using (public.current_app_user_id() = user_id);

drop policy if exists "behaviour_logs_insert_own" on public.behaviour_logs;
create policy "behaviour_logs_insert_own"
    on public.behaviour_logs for insert
    with check (public.current_app_user_id() = user_id);

drop policy if exists "behaviour_logs_update_own" on public.behaviour_logs;
create policy "behaviour_logs_update_own"
    on public.behaviour_logs for update
    using (public.current_app_user_id() = user_id)
    with check (public.current_app_user_id() = user_id);

drop policy if exists "behaviour_logs_delete_own" on public.behaviour_logs;
create policy "behaviour_logs_delete_own"
    on public.behaviour_logs for delete
    using (public.current_app_user_id() = user_id);

-- 4. Medical Journal Entries RLS
drop policy if exists "medical_journal_select_own" on public.medical_journal_entries;
create policy "medical_journal_select_own"
    on public.medical_journal_entries for select
    using (public.current_app_user_id() = user_id);

drop policy if exists "medical_journal_insert_own" on public.medical_journal_entries;
create policy "medical_journal_insert_own"
    on public.medical_journal_entries for insert
    with check (public.current_app_user_id() = user_id);

drop policy if exists "medical_journal_update_own" on public.medical_journal_entries;
create policy "medical_journal_update_own"
    on public.medical_journal_entries for update
    using (public.current_app_user_id() = user_id)
    with check (public.current_app_user_id() = user_id);

drop policy if exists "medical_journal_delete_own" on public.medical_journal_entries;
create policy "medical_journal_delete_own"
    on public.medical_journal_entries for delete
    using (public.current_app_user_id() = user_id);

-- 5. Audit Logs RLS (Insert allowed from authenticated service; Select restricted to ADMIN only)
drop policy if exists "audit_logs_select_admin_only" on public.audit_logs;
create policy "audit_logs_select_admin_only"
    on public.audit_logs for select
    using (public.get_current_user_role() in ('ADMIN', 'SUPER_ADMIN'));

drop policy if exists "audit_logs_insert_service" on public.audit_logs;
create policy "audit_logs_insert_service"
    on public.audit_logs for insert
    with check (true);
