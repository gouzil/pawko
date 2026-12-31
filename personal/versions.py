"""Transactional local activation. All arguments here come from the trusted host.

SQLite and its directory, the authenticated user, the verifier executable, roots,
current revocation list, authorization and build-attestation callbacks must be protected by the
host. This store does not load a view or enforce its runtime capability ceiling.
"""
import base64
import json
import subprocess
from drafts import Drafts


class Versions(Drafts):
    def __init__(self, path, authenticated_user, verifier, root, runtime, authorize, build_attested, revocations=None):
        super().__init__(path, authenticated_user)
        self.verifier, self.root, self.runtime = verifier, root, runtime
        self.authorize, self.build_attested, self.revocations = authorize, build_attested, revocations
        self.db.executescript("""
            CREATE TABLE IF NOT EXISTS candidates (
                user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL,
                package BLOB NOT NULL, identity TEXT NOT NULL, build INTEGER NOT NULL,
                PRIMARY KEY(user, app, request));
            CREATE TABLE IF NOT EXISTS current_versions (
                user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL,
                package BLOB NOT NULL, identity TEXT NOT NULL, build INTEGER NOT NULL,
                PRIMARY KEY(user, app));
            CREATE TABLE IF NOT EXISTS activations (
                user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL,
                identity TEXT NOT NULL, build INTEGER NOT NULL,
                PRIMARY KEY(user, app, request));
        """)

    def _verify(self, app, package, approved):
        payload = dict(package=base64.b64encode(package).decode(), root=self.root,
                       app_id=app, runtime=self.runtime, approved=approved,
                       revocations=self.revocations)
        result = subprocess.run([self.verifier], input=json.dumps(payload), text=True,
                                capture_output=True, timeout=30, check=False)
        if result.returncode:
            raise ValueError("package verification failed: " + result.stderr.strip())
        result = json.loads(result.stdout)
        if not isinstance(result.get("build"), int) or not 0 <= result["build"] < 2**63:
            raise ValueError("invalid build")
        return result

    def preview(self, app, request, package, approved):
        """Verify and save a candidate, keeping current version and inputs untouched."""
        with self.db:
            self.db.execute("BEGIN IMMEDIATE")
            if not self.authorize(self.user, app, "preview"):
                raise PermissionError("preview denied")
            if not self.db.execute("SELECT 1 FROM requests WHERE user=? AND app=? AND request=?",
                                   (self.user, app, request)).fetchone():
                raise KeyError(request)
            if not self.build_attested(self.user, app, request, package):
                raise PermissionError("isolated build attestation missing")
            verified = self._verify(app, package, approved)
            previous = self.db.execute("SELECT identity FROM candidates WHERE user=? AND app=? AND request=?",
                                       (self.user, app, request)).fetchone()
            if previous and previous[0] != verified["identity"]:
                raise ValueError("request already has a different candidate")
            self.db.execute("INSERT OR IGNORE INTO candidates VALUES (?, ?, ?, ?, ?, ?)",
                            (self.user, app, request, package, verified["identity"], verified["build"]))
            return verified

    def enable(self, app, request, approved):
        """Verify again and atomically record one activation per request."""
        with self.db:
            self.db.execute("BEGIN IMMEDIATE")
            if not self.authorize(self.user, app, "enable"):
                raise PermissionError("enable denied")
            candidate = self.db.execute("SELECT package, identity, build FROM candidates WHERE user=? AND app=? AND request=?",
                                        (self.user, app, request)).fetchone()
            if candidate is None:
                raise KeyError(request)
            package, identity, build = candidate
            if not self.build_attested(self.user, app, request, package):
                raise PermissionError("isolated build attestation missing")
            verified = self._verify(app, package, approved)
            if (verified["identity"], verified["build"]) != (identity, build):
                raise ValueError("candidate changed")
            prior = self.db.execute("SELECT identity, build FROM activations WHERE user=? AND app=? AND request=?",
                                    (self.user, app, request)).fetchone()
            current = self.db.execute("SELECT identity, build, request FROM current_versions WHERE user=? AND app=?",
                                      (self.user, app)).fetchone()
            if prior:
                if prior != (identity, build):
                    raise ValueError("activation changed")
                return False
            if current and (build < current[1] or (build == current[1] and identity != current[0])):
                raise ValueError("rollback or conflicting build")
            changed = not current or (identity, build) != current[:2]
            self.db.execute("INSERT INTO activations VALUES (?, ?, ?, ?, ?)", (self.user, app, request, identity, build))
            self.db.execute("""INSERT INTO current_versions VALUES (?, ?, ?, ?, ?, ?)
                ON CONFLICT(user, app) DO UPDATE SET request=excluded.request, package=excluded.package,
                identity=excluded.identity, build=excluded.build""", (self.user, app, request, package, identity, build))
            self.db.execute("UPDATE requests SET status='enabled' WHERE user=? AND app=? AND request=?",
                            (self.user, app, request))
            return changed

    def resume(self, app, request, package, approved, connected):
        """Resume a queued request after the host reports connectivity.

        Preview and activation have separate durable transactions; a crash in
        between leaves a retryable candidate. The caller owns connectivity and
        must provide trusted authorization and build-attestation callbacks.
        """
        if not isinstance(connected, bool):
            raise ValueError("connected must be a boolean")
        if not self.db.execute("SELECT 1 FROM requests WHERE user=? AND app=? AND request=?",
                               (self.user, app, request)).fetchone():
            raise KeyError(request)
        if not connected:
            return "waiting"
        if package is None:
            raise ValueError("package required when connected")
        self.preview(app, request, package, approved)
        return "enabled" if self.enable(app, request, approved) else "already_enabled"

    def reopen(self, app, approved):
        if not self.authorize(self.user, app, "open"):
            raise PermissionError("open denied")
        row = self.db.execute("SELECT package, identity, build, request FROM current_versions WHERE user=? AND app=?",
                              (self.user, app)).fetchone()
        if row is None:
            return None
        if not self.build_attested(self.user, app, row[3], row[0]):
            raise PermissionError("isolated build attestation missing")
        verified = self._verify(app, row[0], approved)
        if (verified["identity"], verified["build"]) != (row[1], row[2]):
            raise ValueError("current version changed")
        return row[0]
