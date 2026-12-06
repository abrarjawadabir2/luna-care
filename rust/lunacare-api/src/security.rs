use hmac::{Hmac, Mac};
use ipnet::IpNet;
use rand::{rngs::OsRng, Rng};
use serde_json::{Map, Value};
use sha2::Sha256;
use std::net::IpAddr;
use std::str::FromStr;
use std::sync::OnceLock;
use subtle::ConstantTimeEq;
use unicode_normalization::UnicodeNormalization;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy)]
pub enum HashPurpose {
    EmailRateLimit,
    PhoneRateLimit,
    IpRateLimit,
    DeviceRateLimit,
    AuditReference,
    TokenFingerprint,
}

impl HashPurpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EmailRateLimit => "email_rate_limit",
            Self::PhoneRateLimit => "phone_rate_limit",
            Self::IpRateLimit => "ip_rate_limit",
            Self::DeviceRateLimit => "device_rate_limit",
            Self::AuditReference => "audit_reference",
            Self::TokenFingerprint => "token_fingerprint",
        }
    }
}

/// Purpose-separated HMAC-SHA256 matching `backend/src/security/index.ts`.
pub fn purpose_separated_hash(secret: &str, purpose: HashPurpose, value: &str) -> String {
    let normalized = value.trim().to_lowercase();
    let payload = format!("{}:{normalized}", purpose.as_str());
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts arbitrary key lengths");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Constant-time string comparison.
pub fn safe_timing_compare(a: &str, b: &str) -> bool {
    let ba = a.as_bytes();
    let bb = b.as_bytes();
    if ba.len() != bb.len() {
        return false;
    }
    bool::from(ba.ct_eq(bb))
}

/// Cryptographically secure 6-digit numeric OTP code (`100000..=999999`).
pub fn generate_secure_otp() -> String {
    let code: u32 = OsRng.gen_range(100_000..1_000_000);
    code.to_string()
}

// ============================================================================
// CLOUDFLARE TRUSTED PROXY CIDR VALIDATION
// ============================================================================

const CLOUDFLARE_CIDRS: &[&str] = &[
    // IPv4
    "173.245.48.0/20",
    "103.21.244.0/22",
    "103.22.200.0/22",
    "103.31.4.0/22",
    "141.101.64.0/18",
    "108.162.192.0/18",
    "190.93.240.0/20",
    "188.114.96.0/20",
    "197.234.240.0/22",
    "198.41.128.0/17",
    "162.158.0.0/15",
    "104.16.0.0/13",
    "104.24.0.0/14",
    "172.64.0.0/13",
    "131.0.72.0/22",
    // IPv6
    "2400:cb00::/32",
    "2606:4700::/32",
    "2803:f800::/32",
    "2405:b500::/32",
    "2405:8100::/32",
    "2a06:98c0::/29",
    "2c0f:f248::/32",
];

fn cloudflare_networks() -> &'static Vec<IpNet> {
    static NETS: OnceLock<Vec<IpNet>> = OnceLock::new();
    NETS.get_or_init(|| {
        CLOUDFLARE_CIDRS
            .iter()
            .filter_map(|cidr| IpNet::from_str(cidr).ok())
            .collect()
    })
}

fn canonical_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(v6),
        },
        IpAddr::V4(v4) => IpAddr::V4(v4),
    }
}

pub fn is_trusted_proxy_peer(peer: IpAddr, trust_cloudflare_headers: bool) -> bool {
    if !trust_cloudflare_headers {
        return false;
    }
    let canonical = canonical_ip(peer);
    if canonical.is_loopback() {
        return true;
    }
    cloudflare_networks()
        .iter()
        .any(|net| net.contains(&canonical))
}

pub fn extract_trusted_client_ip(
    peer_ip: Option<IpAddr>,
    cf_connecting_ip: Option<&str>,
    trust_cloudflare_headers: bool,
) -> String {
    let Some(peer) = peer_ip else {
        return "unknown".to_string();
    };
    let canonical_peer = canonical_ip(peer);
    if is_trusted_proxy_peer(canonical_peer, trust_cloudflare_headers) {
        if let Some(raw_cf) = cf_connecting_ip {
            let trimmed = raw_cf.trim();
            if !trimmed.is_empty() && !trimmed.contains(',') {
                if let Ok(parsed_cf) = IpAddr::from_str(trimmed) {
                    return canonical_ip(parsed_cf).to_string();
                }
            }
        }
    }
    canonical_peer.to_string()
}

// ============================================================================
// URL, BIO, AND AI OUTPUT XSS SANITIZATION
// ============================================================================

pub fn is_safe_url(raw_url: &str) -> bool {
    is_safe_url_for_env(raw_url, true)
}

pub fn is_safe_url_for_env(raw_url: &str, allow_dev_localhost: bool) -> bool {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return false;
    }
    if trimmed.chars().any(|c| c <= '\u{001F}' || c == '\u{007F}') {
        return false;
    }
    let compact_lower: String = trimmed
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();

    for bad_prefix in [
        "javascript:",
        "vbscript:",
        "data:",
        "blob:",
        "file:",
        "about:",
    ] {
        if compact_lower.starts_with(bad_prefix) {
            return false;
        }
    }
    if trimmed.starts_with("//") || trimmed.contains("..") {
        return false;
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '<' | '>' | '"' | '\'' | '\\' | ' '))
    {
        return false;
    }

    if let Some(rest) = trimmed.strip_prefix("https://") {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        return !authority.is_empty() && !authority.contains('@');
    }
    if let Some(rest) = trimmed.strip_prefix("http://") {
        if !allow_dev_localhost {
            return false;
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        if authority.is_empty() || authority.contains('@') {
            return false;
        }
        let (host, port_opt) = match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        };
        if let Some(port) = port_opt {
            if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
                return false;
            }
        }
        return host == "localhost" || host == "127.0.0.1";
    }

    // Safe relative storage key (e.g. uploads/... or avatars/... or user_...)
    let valid_key_chars = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-'));
    valid_key_chars
        && (trimmed.starts_with('/')
            || trimmed.starts_with("uploads/")
            || trimmed.starts_with("avatars/")
            || trimmed.starts_with("user_"))
}

pub fn sanitize_user_bio(raw_bio: &str) -> String {
    let mut s = raw_bio.to_string();
    for tag in ["script", "style", "iframe", "object", "svg", "form"] {
        s = strip_paired_tag_ci(&s, tag);
    }

    // Strip any remaining <...> HTML tags
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }

    loop {
        let prev = out.clone();
        for proto in ["javascript:", "vbscript:", "data:text/html"] {
            out = replace_ci(&out, proto, "");
        }
        if out == prev {
            break;
        }
    }

    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(500).collect()
}

fn strip_paired_tag_ci(input: &str, tag: &str) -> String {
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    let mut current = input.to_string();
    loop {
        let lower = current.to_ascii_lowercase();
        let Some(start) = lower.find(&open_pat) else {
            break;
        };
        if let Some(rel_end) = lower[start..].find(&close_pat) {
            let end = start + rel_end + close_pat.len();
            current.replace_range(start..end, "");
        } else {
            current.truncate(start);
            break;
        }
    }
    current
}

fn replace_ci(input: &str, needle_lower: &str, replacement: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let lower = input.to_ascii_lowercase();
    let mut last = 0;
    while let Some(pos) = lower[last..].find(needle_lower) {
        let abs = last + pos;
        result.push_str(&input[last..abs]);
        result.push_str(replacement);
        last = abs + needle_lower.len();
    }
    result.push_str(&input[last..]);
    result
}

pub fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            '/' => out.push_str("&#x2F;"),
            '`' => out.push_str("&#x60;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn sanitize_ai_output(raw_text: &str) -> (String, bool) {
    let lower = raw_text.to_ascii_lowercase();
    let flagged = [
        "<script",
        "javascript:",
        "onerror=",
        "onload=",
        "<iframe",
        "<svg",
        "<object",
        "<embed",
        "<img",
        "<form",
        "<style",
    ]
    .iter()
    .any(|pat| lower.contains(pat));
    (escape_html(raw_text), flagged)
}

// ============================================================================
// USERNAME VALIDATION & NORMALIZATION
// ============================================================================

const RESERVED_USERNAMES: &[&str] = &[
    "admin",
    "administrator",
    "root",
    "system",
    "support",
    "help",
    "security",
    "moderator",
    "staff",
    "official",
    "lunacare",
    "luna_care",
    "luna",
    "api",
    "www",
    "mail",
    "account",
    "accounts",
    "billing",
    "privacy",
    "terms",
    "legal",
    "status",
    "health",
    "auth",
    "login",
    "signup",
    "register",
    "settings",
    "me",
    "profile",
    "user",
    "users",
    "null",
    "undefined",
    "anonymous",
    "guest",
    "doctor",
    "nurse",
    "compliance",
    "emergency",
    "crisis",
    "internal",
    "operator",
    "moderation",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsernameValidation {
    pub valid: bool,
    pub raw_username: Option<String>,
    pub normalized: Option<String>,
    pub error_code: Option<&'static str>,
    pub error_message: Option<&'static str>,
}

pub fn is_reserved_username(normalized: &str) -> bool {
    if RESERVED_USERNAMES.contains(&normalized) {
        return true;
    }
    normalized.starts_with("lunacare_admin")
        || normalized.starts_with("lunacare_support")
        || normalized.starts_with("lunacare_official")
        || normalized.starts_with("lunacare_team")
        || normalized.starts_with("lunacare_security")
        || normalized.starts_with("lunacare_staff")
        || normalized.starts_with("lunacare_help")
        || normalized.starts_with("lunacare_system")
        || normalized.starts_with("official_lunacare")
        || normalized.starts_with("official_")
        || normalized.ends_with("_official")
        || normalized.starts_with("admin_")
        || normalized.starts_with("support_")
        || normalized.starts_with("security_")
}

pub fn normalize_username(raw: &str) -> String {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix('@').unwrap_or(trimmed);
    stripped.nfkc().collect::<String>().to_lowercase()
}

pub fn validate_username(raw: &str) -> UsernameValidation {
    let trimmed = raw.trim();
    let cleaned = trimmed.strip_prefix('@').unwrap_or(trimmed);

    if cleaned.chars().any(|c| {
        matches!(
            c,
            '\u{0000}'..='\u{001F}'
                | '\u{007F}'..='\u{009F}'
                | '\u{200B}'..='\u{200D}'
                | '\u{FEFF}'
                | '\u{202A}'..='\u{202E}'
                | '\u{00A0}'
        )
    }) {
        return UsernameValidation {
            valid: false,
            raw_username: None,
            normalized: None,
            error_code: Some("USERNAME_INVALID"),
            error_message: Some("Username contains invisible or control characters."),
        };
    }

    let char_len = cleaned.chars().count();
    if !(3..=30).contains(&char_len) {
        return UsernameValidation {
            valid: false,
            raw_username: None,
            normalized: None,
            error_code: Some("USERNAME_INVALID"),
            error_message: Some("Username must contain 3–30 characters."),
        };
    }

    if !cleaned
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    {
        return UsernameValidation {
            valid: false,
            raw_username: None,
            normalized: None,
            error_code: Some("USERNAME_INVALID"),
            error_message: Some(
                "Only letters, numbers, periods, hyphens, and underscores are allowed.",
            ),
        };
    }

    if cleaned.starts_with(['.', '_', '-']) {
        return UsernameValidation {
            valid: false,
            raw_username: None,
            normalized: None,
            error_code: Some("USERNAME_INVALID"),
            error_message: Some("Username cannot start with a period, hyphen, or underscore."),
        };
    }

    if cleaned.ends_with(['.', '_', '-']) {
        return UsernameValidation {
            valid: false,
            raw_username: None,
            normalized: None,
            error_code: Some("USERNAME_INVALID"),
            error_message: Some("Username cannot end with a period, hyphen, or underscore."),
        };
    }

    let bytes = cleaned.as_bytes();
    if bytes
        .windows(2)
        .any(|w| matches!(w[0], b'-' | b'.' | b'_') && matches!(w[1], b'-' | b'.' | b'_'))
    {
        return UsernameValidation {
            valid: false,
            raw_username: None,
            normalized: None,
            error_code: Some("USERNAME_INVALID"),
            error_message: Some(
                "Username cannot contain consecutive periods, hyphens, or underscores.",
            ),
        };
    }

    let normalized = cleaned.nfkc().collect::<String>().to_lowercase();
    if is_reserved_username(&normalized) {
        return UsernameValidation {
            valid: false,
            raw_username: None,
            normalized: None,
            error_code: Some("USERNAME_RESERVED"),
            error_message: Some("Username is not available."),
        };
    }

    UsernameValidation {
        valid: true,
        raw_username: Some(cleaned.to_string()),
        normalized: Some(normalized),
        error_code: None,
        error_message: None,
    }
}

// ============================================================================
// AUDIT METADATA SANITIZER
// ============================================================================

const PROHIBITED_EXACT_KEYS: &[&str] = &[
    "password",
    "otp",
    "token",
    "accesstoken",
    "refreshtoken",
    "authorization",
    "cookie",
    "geminiapikey",
    "apikey",
    "databasepassword",
    "servicerolekey",
    "oauthsecret",
    "smssecret",
    "secret",
    "medicaljournal",
    "journalcontent",
    "symptomnotes",
    "notesencrypted",
    "notes",
    "note",
    "medicalnote",
    "moodtext",
    "crisissupport",
    "crisismessage",
    "crisistext",
    "exactgps",
    "gps",
    "latitude",
    "longitude",
    "lat",
    "lng",
    "filecontent",
    "documentcontents",
    "buffer",
    "payload",
];

const PROHIBITED_SUBSTRINGS: &[&str] = &[
    "password",
    "otp",
    "token",
    "secret",
    "authorization",
    "cookie",
    "gemini",
    "journal",
    "symptom",
    "note",
    "medical",
    "crisis",
    "gps",
    "latitude",
    "longitude",
    "document",
];

pub fn is_prohibited_audit_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    let stripped: String = lower.chars().filter(|c| *c != '-' && *c != '_').collect();
    if PROHIBITED_EXACT_KEYS.contains(&stripped.as_str()) {
        return true;
    }
    PROHIBITED_SUBSTRINGS.iter().any(|sub| lower.contains(sub))
}

pub fn sanitize_audit_metadata(value: &Value, depth: usize) -> Value {
    if depth > 5 {
        return Value::String("[MAX_DEPTH]".to_string());
    }
    match value {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|v| sanitize_audit_metadata(v, depth + 1))
                .collect(),
        ),
        Value::Object(map) => {
            let mut clean = Map::new();
            for (k, v) in map {
                if is_prohibited_audit_key(k) {
                    continue;
                }
                clean.insert(k.clone(), sanitize_audit_metadata(v, depth + 1));
            }
            Value::Object(clean)
        }
        other => other.clone(),
    }
}
