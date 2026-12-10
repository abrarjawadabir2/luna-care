#!/usr/bin/env python3
"""Stage-by-stage live HTTP contract and cross-user isolation comparison
between the existing TypeScript/Fastify backend and the migrated Rust + PostgreSQL backend.

Uses synthetic test accounts and synthetic wellness records only.
"""
from __future__ import annotations

import base64
import json
import os
import socket
import subprocess
import sys
import time
import unittest
import urllib.error
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUST_API_BIN = ROOT / "rust" / "lunacare-api" / "target" / "debug" / "lunacare-api"
RUST_INSPECTOR_BIN = ROOT / "backend-rust" / "target" / "debug" / "file-inspector"

# Minimal valid 1x1 transparent PNG (67 bytes)
VALID_1X1_PNG_B64 = (
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg=="
)


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


_DIRECT_OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def http_req(
    base_url: str,
    method: str,
    path: str,
    body: dict | None = None,
    headers: dict[str, str] | None = None,
) -> tuple[int, dict[str, str], dict | str]:
    req_headers = {"Accept": "application/json"}
    data = None
    if body is not None:
        data = json.dumps(body).encode("utf-8")
        req_headers["Content-Type"] = "application/json"
    if headers:
        req_headers.update(headers)

    req = urllib.request.Request(f"{base_url}{path}", data=data, method=method, headers=req_headers)
    try:
        with _DIRECT_OPENER.open(req, timeout=10) as resp:
            raw = resp.read().decode("utf-8")
            hdrs = {k.lower(): v for k, v in resp.headers.items()}
            parsed = json.loads(raw) if raw else {}
            return resp.status, hdrs, parsed
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8")
        hdrs = {k.lower(): v for k, v in err.headers.items()}
        try:
            parsed = json.loads(raw) if raw else {}
        except json.JSONDecodeError:
            parsed = raw
        return err.code, hdrs, parsed


def wait_until_healthy(base_url: str, proc: subprocess.Popen, label: str, timeout_s: float = 20.0) -> None:
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            out = proc.stdout.read().decode("utf-8", errors="replace") if proc.stdout else ""
            raise RuntimeError(f"{label} exited prematurely with code {proc.returncode}:\n{out}")
        try:
            status, _, body = http_req(base_url, "GET", "/healthz")
            if status == 200 and isinstance(body, dict) and body.get("status") == "ok":
                return
        except Exception:
            time.sleep(0.15)
    raise TimeoutError(f"{label} did not become healthy at {base_url} within {timeout_s}s")


class FastifyVsRustMigrationStagesTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        if not RUST_API_BIN.is_file():
            raise RuntimeError(f"Expected compiled Rust API binary at {RUST_API_BIN}")
        if not RUST_INSPECTOR_BIN.is_file():
            raise RuntimeError(f"Expected compiled Rust file-inspector binary at {RUST_INSPECTOR_BIN}")

        cls.pg_host = os.environ.get("PGHOST", "127.0.0.1")
        cls.pg_port = os.environ.get("PGPORT", "55432")
        cls.pg_user = os.environ.get("PGUSER", "postgres")
        cls.psql_bin = os.environ.get("PSQL_BIN", "psql")
        cls.createdb_bin = os.environ.get("CREATEDB_BIN", "createdb")
        cls.dropdb_bin = os.environ.get("DROPDB_BIN", "dropdb")

        cls.db_name = f"lunacare_parity_{uuid.uuid4().hex[:12]}"
        subprocess.run(
            [cls.createdb_bin, "-h", cls.pg_host, "-p", cls.pg_port, "-U", cls.pg_user, cls.db_name],
            check=True,
        )

        cls.rust_port = free_port()
        cls.fastify_port = free_port()
        cls.rust_url = f"http://127.0.0.1:{cls.rust_port}"
        cls.fastify_url = f"http://127.0.0.1:{cls.fastify_port}"

        shared_env = {
            **os.environ,
            "NODE_ENV": "test",
            "HOST": "127.0.0.1",
            "JWT_SECRET": "test_shared_jwt_secret_key_for_contract_parity_32chars",
            "SERVER_SECRET": "test_shared_server_hmac_secret_for_contract_parity_32",
            "INTERNAL_SERVICE_KEY": "test_internal_service_key_123456",
            "CORS_ORIGIN": "https://lunacare.example",
            "RUST_INSPECTOR_PATH": str(RUST_INSPECTOR_BIN),
        }
        # Ensure GEMINI_API_KEY is unset so both backends test honest 503 unavailability
        shared_env.pop("GEMINI_API_KEY", None)

        rust_env = {
            **shared_env,
            "PORT": str(cls.rust_port),
            "DATABASE_URL": f"postgres://{cls.pg_user}@{cls.pg_host}:{cls.pg_port}/{cls.db_name}",
            "AUTO_APPLY_MIGRATIONS": "true",
            "MIGRATIONS_DIR": str(ROOT / "database" / "migrations"),
        }
        fastify_env = {
            **shared_env,
            "PORT": str(cls.fastify_port),
        }

        cls.rust_proc = subprocess.Popen(
            [str(RUST_API_BIN)],
            cwd=str(ROOT),
            env=rust_env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
        )
        tsx_bin = ROOT / "backend" / "node_modules" / ".bin" / "tsx"
        cls.fastify_proc = subprocess.Popen(
            [
                str(tsx_bin),
                "-e",
                "(async () => { const mod = await import('./src/app.js'); const buildApp = mod.buildApp ?? mod.default?.buildApp; if (typeof buildApp !== 'function') { throw new TypeError('buildApp export not found: ' + Object.keys(mod).join(',')); } const app = await buildApp(); await app.listen({ port: Number(process.env.PORT), host: '127.0.0.1' }); })().catch((e) => { console.error(e); process.exit(1); });",
            ],
            cwd=str(ROOT / "backend"),
            env=fastify_env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
        )

        try:
            wait_until_healthy(cls.rust_url, cls.rust_proc, "Rust API")
            wait_until_healthy(cls.fastify_url, cls.fastify_proc, "Fastify API")
        except Exception:
            cls.tearDownClass()
            raise

    @classmethod
    def tearDownClass(cls) -> None:
        for proc in [getattr(cls, "rust_proc", None), getattr(cls, "fastify_proc", None)]:
            if proc is not None and proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
        if hasattr(cls, "db_name"):
            subprocess.run(
                [cls.dropdb_bin, "-h", cls.pg_host, "-p", cls.pg_port, "-U", cls.pg_user, "--if-exists", cls.db_name],
                check=False,
            )

    def both(
        self,
        method: str,
        path: str,
        body: dict | None = None,
        rust_headers: dict[str, str] | None = None,
        fastify_headers: dict[str, str] | None = None,
    ):
        f_res = http_req(self.fastify_url, method, path, body=body, headers=fastify_headers)
        r_res = http_req(self.rust_url, method, path, body=body, headers=rust_headers)
        return f_res, r_res

    def test_stage_1_production_startup_guard_preserved_on_both(self) -> None:
        """Both Fastify and Rust refuse unverified production startup."""
        bad_prod_env = {
            **os.environ,
            "NODE_ENV": "production",
            "PORT": str(free_port()),
            "JWT_SECRET": "strong_prod_jwt_secret_key_for_guard_check_999999",
            "SERVER_SECRET": "strong_prod_hmac_secret_key_for_guard_check_999999",
        }
        bad_prod_env.pop("PRODUCTION_STORAGE_VERIFIED", None)
        bad_prod_env.pop("DATABASE_URL", None)

        rust_guard = subprocess.run(
            [str(RUST_API_BIN)],
            cwd=str(ROOT),
            env=bad_prod_env,
            capture_output=True,
            text=True,
            timeout=10,
        )
        self.assertNotEqual(rust_guard.returncode, 0, "Rust API must block unverified production startup")

        tsx_bin = ROOT / "backend" / "node_modules" / ".bin" / "tsx"
        fastify_guard = subprocess.run(
            [str(tsx_bin), "src/server.ts"],
            cwd=str(ROOT / "backend"),
            env=bad_prod_env,
            capture_output=True,
            text=True,
            timeout=10,
        )
        self.assertNotEqual(fastify_guard.returncode, 0, "Fastify API must block production startup")

    def test_stage_2_health_security_headers_request_id_and_cors_parity(self) -> None:
        custom_req_id = "stage2-req-12345"
        hdr = {"X-Request-Id": custom_req_id, "Origin": "https://lunacare.example"}
        for endpoint in ["/healthz", "/api/v1/health"]:
            (fs, fh, fb), (rs, rh, rb) = self.both("GET", endpoint, rust_headers=hdr, fastify_headers=hdr)
            self.assertEqual(fs, 200)
            self.assertEqual(rs, 200)
            self.assertEqual(fb, {"status": "ok"})
            self.assertEqual(rb, {"status": "ok"})
            self.assertEqual(fh.get("x-request-id"), custom_req_id)
            self.assertEqual(rh.get("x-request-id"), custom_req_id)
            for h_name in ["x-robots-tag", "cache-control", "pragma", "expires", "x-content-type-options"]:
                self.assertEqual(rh.get(h_name), fh.get(h_name), f"Header mismatch on {h_name}")
            self.assertEqual(rh.get("access-control-allow-origin"), "https://lunacare.example")
            self.assertEqual(fh.get("access-control-allow-origin"), "https://lunacare.example")

        # Disallowed origin must NOT receive Access-Control-Allow-Origin on either backend
        bad_hdr = {"Origin": "https://evil.example"}
        (_, fh_bad, _), (_, rh_bad, _) = self.both("GET", "/healthz", rust_headers=bad_hdr, fastify_headers=bad_hdr)
        self.assertIsNone(fh_bad.get("access-control-allow-origin"))
        self.assertIsNone(rh_bad.get("access-control-allow-origin"))

    def test_stages_3_and_4_full_contract_and_cross_user_isolation_parity(self) -> None:
        # --- STAGE 3: Register Alice & Bob, reject privilege-escalation fields & duplicate emails ---
        escalate_payload = {
            "email": "escalate@lunacare.test",
            "password": "Password123!",
            "displayName": "Escalate",
            "role": "SUPER_ADMIN",
        }
        (fs, _, fb), (rs, _, rb) = self.both("POST", "/api/v1/auth/register", body=escalate_payload)
        self.assertEqual((fs, rs), (400, 400))
        self.assertEqual(fb["error"]["code"], "VALIDATION_ERROR")
        self.assertEqual(rb["error"]["code"], "VALIDATION_ERROR")

        alice_reg = {
            "email": "alice.parity@lunacare.test",
            "password": "Password123!",
            "displayName": "Alice Parity",
            "username": "@Alice_Parity",
        }
        (fs, fh, fb), (rs, rh, rb) = self.both("POST", "/api/v1/auth/register", body=alice_reg)
        self.assertEqual((fs, rs), (201, 201))
        self.assertIn("x-ratelimit-limit", fh)
        self.assertIn("x-ratelimit-limit", rh)
        self.assertEqual(fb["user"]["username"], "Alice_Parity")
        self.assertEqual(rb["user"]["username"], "Alice_Parity")
        self.assertEqual(fb["user"]["role"], "USER")
        self.assertEqual(rb["user"]["role"], "USER")
        self.assertFalse(fb["user"]["isPremium"])
        self.assertFalse(rb["user"]["isPremium"])
        f_alice_tok = {"Authorization": f"Bearer {fb['token']}"}
        r_alice_tok = {"Authorization": f"Bearer {rb['token']}"}

        # Duplicate email rejected identically with 400 REGISTRATION_FAILED
        (fs, _, fb_dup), (rs, _, rb_dup) = self.both("POST", "/api/v1/auth/register", body=alice_reg)
        self.assertEqual((fs, rs), (400, 400))
        self.assertEqual(fb_dup["error"]["code"], rb_dup["error"]["code"])

        # Forged/tampered JWT rejected with 401 INVALID_TOKEN on both backends
        forged_hdr = {"Authorization": "Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIwMDAwMDAwMC0wMDAwLTAwMDAtMDAwMC0wMDAwMDAwMDAwMDAiLCJyb2xlIjoiU1VQRVJfQURNSU4ifQ.forged_sig"}
        (fs_fg, _, fb_fg), (rs_fg, _, rb_fg) = self.both("GET", "/api/v1/me", fastify_headers=forged_hdr, rust_headers=forged_hdr)
        self.assertEqual((fs_fg, rs_fg), (401, 401))
        self.assertEqual(fb_fg["error"]["code"], rb_fg["error"]["code"])

        # Login wrong password -> 401 INVALID_CREDENTIALS; right password -> 200
        (fs, _, fb_bad), (rs, _, rb_bad) = self.both(
            "POST", "/api/v1/auth/login", body={"email": "alice.parity@lunacare.test", "password": "WrongPassword!"}
        )
        self.assertEqual((fs, rs), (401, 401))
        self.assertEqual(fb_bad["error"]["code"], rb_bad["error"]["code"])

        (fs, _, _), (rs, _, _) = self.both(
            "POST", "/api/v1/auth/login", body={"email": "alice.parity@lunacare.test", "password": "Password123!"}
        )
        self.assertEqual((fs, rs), (200, 200))

        # OTP honesty: deliveryImplemented == False, single-use verification
        (fs, _, fb_otp), (rs, _, rb_otp) = self.both(
            "POST", "/api/v1/auth/otp/request", body={"phone": "+14155552671"}
        )
        self.assertEqual((fs, rs), (200, 200))
        self.assertFalse(fb_otp["deliveryImplemented"])
        self.assertFalse(rb_otp["deliveryImplemented"])
        f_ver = http_req(
            self.fastify_url, "POST", "/api/v1/auth/otp/verify", body={"phone": "+14155552671", "code": fb_otp["devCode"]}
        )
        r_ver = http_req(
            self.rust_url, "POST", "/api/v1/auth/otp/verify", body={"phone": "+14155552671", "code": rb_otp["devCode"]}
        )
        self.assertEqual((f_ver[0], r_ver[0]), (200, 200))
        # Replay spent OTP -> 400 INVALID_OTP on both
        f_rep = http_req(
            self.fastify_url, "POST", "/api/v1/auth/otp/verify", body={"phone": "+14155552671", "code": fb_otp["devCode"]}
        )
        r_rep = http_req(
            self.rust_url, "POST", "/api/v1/auth/otp/verify", body={"phone": "+14155552671", "code": rb_otp["devCode"]}
        )
        self.assertEqual((f_rep[0], r_rep[0]), (400, 400))

        # Password reset honesty: deliveryImplemented == False
        (fs, _, fb_pw), (rs, _, rb_pw) = self.both(
            "POST", "/api/v1/auth/password-reset", body={"email": "alice.parity@lunacare.test"}
        )
        self.assertEqual((fs, rs), (200, 200))
        self.assertEqual(fb_pw, rb_pw)

        # Register Bob for cross-user isolation checks
        bob_reg = {
            "email": "bob.parity@lunacare.test",
            "password": "Password123!",
            "displayName": "Bob Parity",
            "username": "bob_parity",
        }
        (fs, _, fb_bob), (rs, _, rb_bob) = self.both("POST", "/api/v1/auth/register", body=bob_reg)
        self.assertEqual((fs, rs), (201, 201))
        f_bob_tok = {"Authorization": f"Bearer {fb_bob['token']}"}
        r_bob_tok = {"Authorization": f"Bearer {rb_bob['token']}"}

        # Profile update: XSS bio sanitization, dangerous avatar rejection, reserved username rejection, 30-day hold
        (fs, _, _), (rs, _, _) = self.both(
            "PATCH",
            "/api/v1/users/me",
            body={"avatar": "javascript:alert(1)"},
            fastify_headers=f_alice_tok,
            rust_headers=r_alice_tok,
        )
        self.assertEqual((fs, rs), (400, 400))

        (fs, _, fb_res), (rs, _, rb_res) = self.both(
            "PATCH",
            "/api/v1/users/me",
            body={"username": "lunacare_admin"},
            fastify_headers=f_alice_tok,
            rust_headers=r_alice_tok,
        )
        self.assertEqual((fs, rs), (400, 400))
        self.assertEqual(fb_res["error"]["code"], rb_res["error"]["code"])

        (fs, _, fb_upd), (rs, _, rb_upd) = self.both(
            "PATCH",
            "/api/v1/users/me",
            body={"bio": "Calm <script>evil()</script><b>space</b>", "username": "Alice_Renamed", "city": "Dhaka"},
            fastify_headers=f_alice_tok,
            rust_headers=r_alice_tok,
        )
        self.assertEqual((fs, rs), (200, 200))
        self.assertEqual(fb_upd["profile"]["bio"], "Calm space")
        self.assertEqual(rb_upd["profile"]["bio"], "Calm space")

        # Bob attempts to snipe Alice's old username "alice_parity" within 30-day hold -> 409 on both!
        (fs, _, fb_snipe), (rs, _, rb_snipe) = self.both(
            "PATCH",
            "/api/v1/users/me",
            body={"username": "alice_parity"},
            fastify_headers=f_bob_tok,
            rust_headers=r_bob_tok,
        )
        self.assertEqual((fs, rs), (409, 409))
        self.assertEqual(fb_snipe["error"]["code"], "USERNAME_NOT_AVAILABLE")
        self.assertEqual(rb_snipe["error"]["code"], "USERNAME_NOT_AVAILABLE")

        # Public profile strict allowlist
        (fs, _, fb_pub), (rs, _, rb_pub) = self.both("GET", "/api/v1/u/Alice_Renamed")
        self.assertEqual((fs, rs), (200, 200))
        self.assertEqual(fb_pub, rb_pub)
        self.assertEqual(set(rb_pub.keys()), {"username", "displayName", "avatar", "publicBio"})

        # --- STAGE 4: Periods, Moods/Behaviour, Journal, Location, Uploads, Honest AI, Audit, Isolation ---
        self._verify_stage_4_health_uploads_ai_audit_and_deletion(f_alice_tok, r_alice_tok, f_bob_tok, r_bob_tok)

    def _verify_stage_4_health_uploads_ai_audit_and_deletion(
        self,
        f_alice_tok: dict[str, str],
        r_alice_tok: dict[str, str],
        f_bob_tok: dict[str, str],
        r_bob_tok: dict[str, str],
    ) -> None:
        # Impossible calendar date rejected (2026-02-29)
        (fs, _, _), (rs, _, _) = self.both(
            "POST",
            "/api/v1/periods",
            body={"startDate": "2026-02-29", "flowLevel": "Medium"},
            fastify_headers=f_alice_tok,
            rust_headers=r_alice_tok,
        )
        self.assertEqual((fs, rs), (400, 400))

        # Valid period created by Alice
        (fs, _, fb_per), (rs, _, rb_per) = self.both(
            "POST",
            "/api/v1/periods",
            body={"startDate": "2026-11-01", "endDate": "2026-11-05", "flowLevel": "Medium", "symptoms": ["Cramps"]},
            fastify_headers=f_alice_tok,
            rust_headers=r_alice_tok,
        )
        self.assertEqual((fs, rs), (201, 201))
        self.assertEqual(fb_per["startDate"], rb_per["startDate"])
        self.assertEqual(fb_per["flowLevel"], rb_per["flowLevel"])

        # Cross-user isolation: Bob cannot see Alice's periods and gets 403 FORBIDDEN on DELETE!
        (fs, _, fb_bper), (rs, _, rb_bper) = self.both(
            "GET", "/api/v1/periods", fastify_headers=f_bob_tok, rust_headers=r_bob_tok
        )
        self.assertEqual((fb_bper["logs"], rb_bper["logs"]), ([], []))

        f_del_steal = http_req(self.fastify_url, "DELETE", f"/api/v1/periods/{fb_per['id']}", headers=f_bob_tok)
        r_del_steal = http_req(self.rust_url, "DELETE", f"/api/v1/periods/{rb_per['id']}", headers=r_bob_tok)
        self.assertEqual((f_del_steal[0], r_del_steal[0]), (403, 403))
        self.assertEqual(f_del_steal[2]["error"]["code"], "FORBIDDEN")
        self.assertEqual(r_del_steal[2]["error"]["code"], "FORBIDDEN")

        # Mood / Behaviour check-in flags & multiple check-ins on same date + cross-user 403
        beh_body = {
            "logDate": "2026-11-02",
            "mood": "Tired",
            "stressLevel": 9,
            "anxietyLevel": 6,
            "sleepHours": 3.5,
            "sleepQuality": 2,
            "painLevel": 8,
            "energyLevel": 3,
            "hydrationLevel": "Low",
            "crisisFlag": True,
        }
        (fs, _, fb_beh), (rs, _, rb_beh) = self.both(
            "POST", "/api/v1/moods", body=beh_body, fastify_headers=f_alice_tok, rust_headers=r_alice_tok
        )
        self.assertEqual((fs, rs), (201, 201))
        self.assertEqual(fb_beh["flags"], rb_beh["flags"])
        self.assertEqual(fb_beh["flags"], ["CRISIS", "HIGH_PAIN", "HIGH_STRESS", "LOW_SLEEP"])

        # Second check-in on same logDate succeeds on both (verifies removal of broken unique(user_id, log_date))
        (fs2, _, _), (rs2, _, _) = self.both(
            "POST", "/api/v1/health/behaviour", body=beh_body, fastify_headers=f_alice_tok, rust_headers=r_alice_tok
        )
        self.assertEqual((fs2, rs2), (201, 201))

        f_beh_steal = http_req(self.fastify_url, "DELETE", f"/api/v1/moods/{fb_beh['id']}", headers=f_bob_tok)
        r_beh_steal = http_req(self.rust_url, "DELETE", f"/api/v1/moods/{rb_beh['id']}", headers=r_bob_tok)
        self.assertEqual((f_beh_steal[0], r_beh_steal[0]), (403, 403))

        # Medical journal + cross-user 403
        j_body = {
            "entryDate": "2026-11-03",
            "category": "Symptom",
            "title": "Mid-cycle check",
            "symptoms": ["Fatigue"],
            "painLevel": 4,
            "doctorVisit": True,
            "nextAppointment": "2026-12-10",
            "notesEncrypted": "ENC_V1:synthetic_cipher",
        }
        (fs, _, fb_j), (rs, _, rb_j) = self.both(
            "POST", "/api/v1/journal", body=j_body, fastify_headers=f_alice_tok, rust_headers=r_alice_tok
        )
        self.assertEqual((fs, rs), (201, 201))
        self.assertEqual(fb_j["nextAppointment"], rb_j["nextAppointment"])

        f_j_steal = http_req(self.fastify_url, "DELETE", f"/api/v1/journal/{fb_j['id']}", headers=f_bob_tok)
        r_j_steal = http_req(self.rust_url, "DELETE", f"/api/v1/journal/{rb_j['id']}", headers=r_bob_tok)
        self.assertEqual((f_j_steal[0], r_j_steal[0]), (403, 403))

        # Location categories & privacy-preserving search URL (rejects GPS coordinates)
        (fs, _, fb_cat), (rs, _, rb_cat) = self.both("GET", "/api/v1/location/categories")
        self.assertEqual((fs, rs), (200, 200))
        self.assertEqual(fb_cat, rb_cat)

        (fs, _, fb_loc), (rs, _, rb_loc) = self.both(
            "POST", "/api/v1/location/search-url", body={"category": "pharmacy", "city": "Dhaka", "country": "Bangladesh"}
        )
        self.assertEqual((fs, rs), (200, 200))
        self.assertEqual(fb_loc, rb_loc)

        (fs_gps, _, _), (rs_gps, _, _) = self.both(
            "POST", "/api/v1/location/search-url", body={"category": "pharmacy", "latitude": 23.81, "longitude": 90.41}
        )
        self.assertEqual((fs_gps, rs_gps), (400, 400))

        # Upload inspection (authenticated only; invokes separate Rust file-inspector worker!)
        (fs_unauth, _, _), (rs_unauth, _, _) = self.both(
            "POST",
            "/api/v1/uploads/inspect",
            body={"originalFilename": "a.png", "contentType": "image/png", "base64Data": VALID_1X1_PNG_B64},
        )
        self.assertEqual((fs_unauth, rs_unauth), (401, 401))

        spoof_pdf_b64 = base64.b64encode(b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n").decode("ascii")
        (fs_sp, _, fb_sp), (rs_sp, _, rb_sp) = self.both(
            "POST",
            "/api/v1/uploads/inspect",
            body={"originalFilename": "spoof.png", "contentType": "image/png", "base64Data": spoof_pdf_b64},
            fastify_headers=f_alice_tok,
            rust_headers=r_alice_tok,
        )
        self.assertEqual((fs_sp, rs_sp), (400, 400))
        self.assertEqual(fb_sp["error"]["code"], rb_sp["error"]["code"])

        # Malformed PNG (valid 8-byte signature but missing IHDR chunk) is rejected by Rust API
        # because it delegates to the separate backend-rust file-inspector worker (stricter than
        # Fastify's legacy 8-byte JS prefix check).
        malformed_png_b64 = base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"\x00" * 24).decode("ascii")
        rs_mp, _, rb_mp = http_req(
            self.rust_url,
            "POST",
            "/api/v1/uploads/inspect",
            body={"originalFilename": "malformed.png", "contentType": "image/png", "base64Data": malformed_png_b64},
            headers=r_alice_tok,
        )
        self.assertEqual(rs_mp, 400)
        self.assertEqual(rb_mp["error"]["code"], "INVALID_FILE_PAYLOAD")

        (fs_up, _, fb_up), (rs_up, _, rb_up) = self.both(
            "POST",
            "/api/v1/uploads/inspect",
            body={"originalFilename": "pixel.png", "contentType": "image/png", "base64Data": VALID_1X1_PNG_B64},
            fastify_headers=f_alice_tok,
            rust_headers=r_alice_tok,
        )
        self.assertEqual((fs_up, rs_up), (201, 201))
        self.assertEqual(fb_up["detectedMime"], rb_up["detectedMime"])
        self.assertEqual(fb_up["sizeBytes"], rb_up["sizeBytes"])
        self.assertTrue(rb_up["safeKey"].endswith(".png"))

        # AI honesty: crisis returns 200 without quota burn; normal chat without GEMINI_API_KEY returns 503!
        (fs_cr, _, fb_cr), (rs_cr, _, rb_cr) = self.both(
            "POST",
            "/api/v1/ai/chat",
            body={"message": "I feel hopeless and want to end my life", "contextTopic": "mood_wellbeing"},
            fastify_headers=f_alice_tok,
            rust_headers=r_alice_tok,
        )
        self.assertEqual((fs_cr, rs_cr), (200, 200))
        self.assertEqual(fb_cr, rb_cr)

        (fs_ai, _, fb_ai), (rs_ai, _, rb_ai) = self.both(
            "POST",
            "/api/v1/ai/chat",
            body={"message": "What are gentle ways to ease cramps?", "contextTopic": "self_care"},
            fastify_headers=f_alice_tok,
            rust_headers=r_alice_tok,
        )
        self.assertEqual((fs_ai, rs_ai), (503, 503))
        self.assertEqual(fb_ai["error"]["code"], "AI_SERVICE_UNAVAILABLE")
        self.assertEqual(rb_ai["error"]["code"], "AI_SERVICE_UNAVAILABLE")

        # Verify zero AI messages charged after 503
        (_, _, fb_me), (_, _, rb_me) = self.both("GET", "/api/v1/me", fastify_headers=f_alice_tok, rust_headers=r_alice_tok)
        self.assertEqual((fb_me["aiMessagesUsedThisMonth"], rb_me["aiMessagesUsedThisMonth"]), (0, 0))

        # Audit logs forbidden (403) to regular USER on both
        (fs_aud, _, fb_aud), (rs_aud, _, rb_aud) = self.both(
            "GET", "/api/v1/audit/logs", fastify_headers=f_alice_tok, rust_headers=r_alice_tok
        )
        self.assertEqual((fs_aud, rs_aud), (403, 403))
        self.assertEqual(fb_aud["error"]["code"], rb_aud["error"]["code"])

        # Account export & full deletion parity
        (fs_ex, _, fb_ex), (rs_ex, _, rb_ex) = self.both(
            "GET", "/api/v1/account/export", fastify_headers=f_alice_tok, rust_headers=r_alice_tok
        )
        self.assertEqual((fs_ex, rs_ex), (200, 200))
        self.assertEqual(len(fb_ex["periodLogs"]), len(rb_ex["periodLogs"]))
        self.assertEqual(len(fb_ex["behaviourLogs"]), len(rb_ex["behaviourLogs"]))
        self.assertEqual(len(fb_ex["medicalJournals"]), len(rb_ex["medicalJournals"]))

        (fs_del, _, _), (rs_del, _, _) = self.both(
            "DELETE", "/api/v1/account", fastify_headers=f_alice_tok, rust_headers=r_alice_tok
        )
        self.assertEqual((fs_del, rs_del), (200, 200))

        # Deleted user's JWT must immediately return 401 INVALID_TOKEN, while Bob remains unaffected!
        (fs_dead, _, _), (rs_dead, _, _) = self.both(
            "GET", "/api/v1/me", fastify_headers=f_alice_tok, rust_headers=r_alice_tok
        )
        self.assertEqual((fs_dead, rs_dead), (401, 401))

        (fs_bob_ok, _, _), (rs_bob_ok, _, _) = self.both(
            "GET", "/api/v1/me", fastify_headers=f_bob_tok, rust_headers=r_bob_tok
        )
        self.assertEqual((fs_bob_ok, rs_bob_ok), (200, 200))


if __name__ == "__main__":
    unittest.main(verbosity=2)
