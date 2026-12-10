-- LunaCare Internal Auth, Upload Metadata, & Deletion Queue Storage
-- Version: 20261205000000_auth_uploads_and_deletion_tables.sql
-- Classification:
--   INTERNAL: otp_records, account_deletion_queue
--   PRIVATE USER DATA: upload_records (metadata only; public document upload remains disabled)

-------------------------------------------------------------------------------
-- 1. OTP RECORDS (Hashed Phone + Hashed Code, 5-Minute TTL, Attempt Cap)
-------------------------------------------------------------------------------
create table if not exists public.otp_records (
    hashed_identifier text primary key,
    code_hash text not null,
    attempts integer not null default 0 check (attempts >= 0 and attempts <= 10),
    expires_at timestamptz not null,
    created_at timestamptz not null default now()
);

create index if not exists otp_records_expires_at_idx
    on public.otp_records (expires_at);

alter table public.otp_records enable row level security;

drop policy if exists "otp_records_service_only" on public.otp_records;
create policy "otp_records_service_only"
    on public.otp_records for all
    using (public.is_trusted_service_context())
    with check (public.is_trusted_service_context());

-------------------------------------------------------------------------------
-- 2. UPLOAD RECORDS (Authenticated Magic-Byte Inspected Metadata Only)
-------------------------------------------------------------------------------
create table if not exists public.upload_records (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references public.users(id) on delete cascade,
    safe_key text not null unique,
    detected_mime text not null check (detected_mime in ('image/jpeg', 'image/png', 'image/webp', 'application/pdf')),
    size_bytes bigint not null check (size_bytes >= 0 and size_bytes <= 5242880),
    status text not null check (status in ('PENDING', 'INSPECTED', 'CONFIRMED', 'ABANDONED')),
    created_at timestamptz not null default now(),
    expires_at timestamptz not null
);

create index if not exists upload_records_user_id_idx
    on public.upload_records (user_id, created_at desc);

create index if not exists upload_records_expires_at_idx
    on public.upload_records (expires_at);

alter table public.upload_records enable row level security;

drop policy if exists "upload_records_select_own" on public.upload_records;
create policy "upload_records_select_own"
    on public.upload_records for select
    using (public.current_app_user_id() = user_id);

drop policy if exists "upload_records_insert_own" on public.upload_records;
create policy "upload_records_insert_own"
    on public.upload_records for insert
    with check (public.current_app_user_id() = user_id);

drop policy if exists "upload_records_delete_own" on public.upload_records;
create policy "upload_records_delete_own"
    on public.upload_records for delete
    using (public.current_app_user_id() = user_id);

-------------------------------------------------------------------------------
-- 3. ACCOUNT DELETION QUEUE
-------------------------------------------------------------------------------
create table if not exists public.account_deletion_queue (
    user_id uuid primary key references public.users(id) on delete cascade,
    queued_at timestamptz not null default now()
);

alter table public.account_deletion_queue enable row level security;

drop policy if exists "deletion_queue_service_or_own" on public.account_deletion_queue;
create policy "deletion_queue_service_or_own"
    on public.account_deletion_queue for all
    using (public.current_app_user_id() = user_id or public.is_trusted_service_context())
    with check (public.current_app_user_id() = user_id or public.is_trusted_service_context());
