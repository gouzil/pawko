"""Local draft and build-request storage; never loads or enables generated code.

The embedding host must supply an authenticated user ID and protect this database
with OS account isolation. A request ID identifies one immutable draft snapshot.
"""
import hashlib
import json
import os
import sqlite3


class Drafts:
    def __init__(self, path, authenticated_user):
        if not authenticated_user:
            raise ValueError("authenticated user required")
        self.user = authenticated_user
        fd = os.open(path, os.O_CREAT | os.O_RDWR, 0o600)
        os.close(fd)
        self.db = sqlite3.connect(path)
        if self.db.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='authority'").fetchone():
            self.db.close()
            raise PermissionError("protected installation requires the shared Rust service")
        self.db.executescript("""
            CREATE TABLE IF NOT EXISTS drafts (
                user TEXT NOT NULL, app TEXT NOT NULL, title TEXT NOT NULL,
                source TEXT NOT NULL, inputs TEXT NOT NULL,
                PRIMARY KEY(user, app));
            CREATE TABLE IF NOT EXISTS requests (
                user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL,
                source TEXT NOT NULL, digest TEXT NOT NULL, status TEXT NOT NULL,
                PRIMARY KEY(user, app, request));
        """)

    def save(self, app, title, source, inputs):
        if not app:
            raise ValueError("app required")
        data = json.dumps(inputs, ensure_ascii=False, sort_keys=True, allow_nan=False)
        with self.db:
            self.db.execute("""INSERT INTO drafts VALUES (?, ?, ?, ?, ?)
                ON CONFLICT(user, app) DO UPDATE SET title=excluded.title,
                source=excluded.source, inputs=excluded.inputs""",
                (self.user, app, title, source, data))

    def open(self, app):
        row = self.db.execute("SELECT title, source, inputs FROM drafts WHERE user=? AND app=?",
                              (self.user, app)).fetchone()
        return None if row is None else (row[0], row[1], json.loads(row[2]))

    def enqueue(self, app, request):
        if not request:
            raise ValueError("request required")
        with self.db:
            self.db.execute("BEGIN IMMEDIATE")
            row = self.db.execute("SELECT source FROM drafts WHERE user=? AND app=?",
                                  (self.user, app)).fetchone()
            if row is None:
                raise KeyError(app)
            source = row[0]
            digest = hashlib.sha256(source.encode()).hexdigest()
            old = self.db.execute("SELECT digest FROM requests WHERE user=? AND app=? AND request=?",
                                  (self.user, app, request)).fetchone()
            if old and old[0] != digest:
                raise ValueError("request ID already names a different draft")
            self.db.execute("INSERT OR IGNORE INTO requests VALUES (?, ?, ?, ?, ?, 'pending')",
                            (self.user, app, request, source, digest))
            return digest

    def pending(self, app):
        return self.db.execute("SELECT request, source, digest FROM requests WHERE user=? AND app=? AND status='pending' ORDER BY rowid",
                               (self.user, app)).fetchall()

    def close(self):
        self.db.close()
