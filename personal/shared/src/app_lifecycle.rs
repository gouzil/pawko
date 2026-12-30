//! Durable, application-scoped stop fence. Only the experimental host can change it.
use crate::{Ticket, policy::Scope, table_exists};
use rusqlite::{Connection, OptionalExtension, params};

pub(crate) fn state(db: &Connection, user: &str, app: &str) -> Result<(i64, bool), String> {
    if !table_exists(db, "app_lifecycle")? {
        return Ok((0, false));
    }
    db.query_row(
        "SELECT generation, disabled FROM app_lifecycle WHERE user=?1 AND app=?2",
        params![user, app],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .map(|row| row.unwrap_or_default())
    .map_err(|e| e.to_string())
}

fn management(action: &str) -> bool {
    matches!(
        action,
        "app.status" | "app.disable" | "app.reenable" | "app.uninstall" | "app.reinstall"
    )
}

pub(crate) fn check_grant(db: &Connection, scope: &Scope) -> Result<(), String> {
    if !management(&scope.action) && state(db, &scope.user, &scope.resource)?.1 {
        return Err("application disabled".into());
    }
    Ok(())
}

pub(crate) fn ticket_stopped(db: &Connection, ticket: &Ticket) -> Result<bool, String> {
    let scope = &ticket.scope;
    let (generation, disabled) = state(db, &scope.user, &scope.resource)?;
    Ok(generation != ticket.app_generation || (disabled && !management(&scope.action)))
}

#[cfg(feature = "experimental-build-activation")]
pub(crate) mod manage {
    use super::{Connection, OptionalExtension, params, state};
    use crate::{
        Service, Ticket, check_authority,
        experimental_activation::{ActivationHead, check_attempt, verify_confirmed},
        recovery::{TrustInput, hash, require_nonconversation_request, trust},
        table_exists,
    };
    use nsh_package::{HostProfile, VerifiedPackage};
    use rusqlite::TransactionBehavior;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct InstalledApp {
        pub build: i64,
        pub installed: bool,
        pub disabled: bool,
        pub draft_retained: bool,
        pub startup_unconfirmed: bool,
        pub startup_failed: bool,
        pub uninstall_receipt: Option<i64>,
    }

    struct Removal {
        generation: i64,
        request: String,
        identity: String,
        build: i64,
        digest: String,
        restored: bool,
    }

    fn removal(db: &Connection, user: &str, app: &str) -> Result<Option<Removal>, String> {
        if !table_exists(db, "app_removals")? {
            return Ok(None);
        }
        db.query_row(
            "SELECT generation,request,identity,build,digest,restored FROM app_removals
             WHERE user=?1 AND app=?2 ORDER BY generation DESC LIMIT 1",
            params![user, app],
            |r| {
                Ok(Removal {
                    generation: r.get(0)?,
                    request: r.get(1)?,
                    identity: r.get(2)?,
                    build: r.get(3)?,
                    digest: r.get(4)?,
                    restored: r.get(5)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    fn installed(db: &Connection, user: &str, app: &str) -> Result<InstalledApp, String> {
        let current: Option<(i64, String)> = db
            .query_row(
                "SELECT v.build, r.status FROM current_versions v
                 JOIN requests r ON r.user=v.user AND r.app=v.app AND r.request=v.request
                 WHERE v.user=?1 AND v.app=?2",
                params![user, app],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let removal = removal(db, user, app)?;
        let (generation, disabled) = state(db, user, app)?;
        let is_installed = current.is_some();
        let (build, status) = match (current, removal.as_ref()) {
            (Some(current), None) => current,
            (Some(current), Some(last)) if last.restored => current,
            (None, Some(last)) if !last.restored && last.generation == generation && disabled => {
                (last.build, String::new())
            }
            (None, None) => return Err("application not installed".into()),
            _ => return Err("application removal state mismatch".into()),
        };
        let draft_retained = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM drafts WHERE user=?1 AND app=?2)",
                params![user, app],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(InstalledApp {
            build,
            installed: is_installed,
            disabled,
            draft_retained,
            startup_unconfirmed: status == "startup_pending",
            startup_failed: status == "startup_failed",
            uninstall_receipt: removal.map(|row| row.generation),
        })
    }

    fn advance(db: &Connection, user: &str, app: &str, disabled: bool) -> Result<i64, String> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS app_lifecycle (
                user TEXT NOT NULL, app TEXT NOT NULL, generation INTEGER NOT NULL CHECK(generation>0),
                disabled INTEGER NOT NULL CHECK(disabled IN (0,1)), PRIMARY KEY(user,app))",
        ).map_err(|e| e.to_string())?;
        db.query_row(
            "INSERT INTO app_lifecycle VALUES (?1,?2,1,?3)
             ON CONFLICT(user,app) DO UPDATE SET disabled=excluded.disabled,generation=generation+1
             WHERE generation<9223372036854775807 RETURNING generation",
            params![user, app, disabled],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())
    }

    fn retire_grants(
        db: &Connection,
        user: &str,
        app: &str,
        keep_enable_controls: bool,
    ) -> Result<(), String> {
        db.execute(
            "DELETE FROM authority_grants WHERE user=?1 AND resource=?2
             AND action NOT IN ('app.status','app.uninstall')
             AND (NOT ?3 OR action NOT IN ('app.disable','app.reenable'))",
            params![user, app, keep_enable_controls],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    // Ordinary management cannot substitute local records for a protected Head.
    fn check_install_receipt(
        db: &Connection,
        user: &str,
        app: &str,
        request: &str,
        identity: &str,
        build: i64,
    ) -> Result<(), String> {
        require_nonconversation_request(db, user, app, request)?;
        let confirmed: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM activations a
                JOIN requests r ON r.user=a.user AND r.app=a.app AND r.request=a.request
                WHERE a.user=?1 AND a.app=?2 AND a.request=?3 AND a.identity=?4 AND a.build=?5
                AND r.status='enabled')
             AND NOT EXISTS(SELECT 1 FROM recovery_intents WHERE user=?1 AND app=?2)",
                params![user, app, request, identity, build],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if !confirmed {
            return Err("installation receipt missing or unresolved".into());
        }
        Ok(())
    }

    fn confirmed_digest(
        db: &Connection,
        ticket: &Ticket,
        app: &str,
        request: &str,
        package: &[u8],
        verified: &VerifiedPackage,
        t: &TrustInput<'_>,
        head: &dyn ActivationHead,
    ) -> Result<String, String> {
        let record = verify_confirmed(db, ticket, app, request, package, verified, t, head)?;
        check_attempt(
            db,
            &ticket.scope.user,
            app,
            request,
            record.operation(),
            false,
            true,
        )?;
        Ok(record.digest_hex())
    }

    impl Service {
        pub(crate) fn installed_app(
            &self,
            ticket: &Ticket,
            app: &str,
        ) -> Result<InstalledApp, String> {
            self.check(ticket, "app.status", app)?;
            let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
            check_authority(&tx, ticket)?;
            installed(&tx, &self.user, app)
        }

        pub(crate) fn disable_app(
            &mut self,
            ticket: &Ticket,
            app: &str,
        ) -> Result<InstalledApp, String> {
            self.check(ticket, "app.disable", app)?;
            let tx = self
                .db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| e.to_string())?;
            check_authority(&tx, ticket)?;
            let mut result = installed(&tx, &self.user, app)?;
            if !result.installed {
                return Err("application not installed".into());
            }
            if !result.disabled {
                advance(&tx, &self.user, app, true)?;
                retire_grants(&tx, &self.user, app, true)?;
                result.disabled = true;
            }
            tx.commit().map_err(|e| e.to_string())?;
            Ok(result)
        }

        pub(crate) fn uninstall_retaining_data(
            &mut self,
            ticket: &Ticket,
            app: &str,
            expected_digest: &str,
            protected: Option<(&TrustInput<'_>, &dyn ActivationHead)>,
        ) -> Result<InstalledApp, String> {
            self.check(ticket, "app.uninstall", app)?;
            let tx = self
                .db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| e.to_string())?;
            check_authority(&tx, ticket)?;
            let mut status = installed(&tx, &self.user, app)?;
            if status.installed {
                let (request, package, identity, build): (String, Vec<u8>, String, i64) = tx
                    .query_row(
                        "SELECT request,package,identity,build FROM current_versions WHERE user=?1 AND app=?2",
                        params![self.user, app], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)),
                    ).map_err(|e| e.to_string())?;
                if hash(&package) != expected_digest {
                    return Err("uninstall selection changed".into());
                }
                let head_digest = if let Some((t, head)) = protected {
                    let verified = pawko_personal_trust::verify(
                        &trust(t)?,
                        &package,
                        "",
                        app,
                        &HostProfile::new(t.runtime),
                        t.approved,
                    )?;
                    Some(confirmed_digest(
                        &tx, ticket, app, &request, &package, &verified, t, head,
                    )?)
                } else {
                    check_install_receipt(&tx, &self.user, app, &request, &identity, build)?;
                    None
                };
                let generation = advance(&tx, &self.user, app, true)?;
                tx.execute_batch(
                    "CREATE TABLE IF NOT EXISTS app_removals (
                        user TEXT NOT NULL, app TEXT NOT NULL, generation INTEGER NOT NULL,
                        request TEXT NOT NULL, identity TEXT NOT NULL, build INTEGER NOT NULL,
                        digest TEXT NOT NULL, restored INTEGER NOT NULL CHECK(restored IN (0,1)),
                        PRIMARY KEY(user,app,generation))",
                )
                .map_err(|e| e.to_string())?;
                tx.execute(
                    "INSERT INTO app_removals VALUES (?1,?2,?3,?4,?5,?6,?7,0)",
                    params![
                        self.user,
                        app,
                        generation,
                        request,
                        identity,
                        build,
                        expected_digest
                    ],
                )
                .map_err(|e| e.to_string())?;
                if let Some(digest) = head_digest {
                    tx.execute_batch(
                        "CREATE TABLE IF NOT EXISTS protected_app_removals (
                            user TEXT NOT NULL, app TEXT NOT NULL, generation INTEGER NOT NULL,
                            head_digest TEXT NOT NULL, PRIMARY KEY(user,app,generation))",
                    )
                    .map_err(|e| e.to_string())?;
                    tx.execute(
                        "INSERT INTO protected_app_removals VALUES (?1,?2,?3,?4)",
                        params![self.user, app, generation, digest],
                    )
                    .map_err(|e| e.to_string())?;
                }
                if tx
                    .execute(
                        "DELETE FROM current_versions WHERE user=?1 AND app=?2",
                        params![self.user, app],
                    )
                    .map_err(|e| e.to_string())?
                    != 1
                {
                    return Err("installed application changed".into());
                }
                retire_grants(&tx, &self.user, app, false)?;
                status = installed(&tx, &self.user, app)?;
            } else if removal(&tx, &self.user, app)?.is_none_or(|row| row.digest != expected_digest)
            {
                return Err("uninstall selection changed".into());
            }
            tx.commit().map_err(|e| e.to_string())?;
            Ok(status)
        }

        pub(crate) fn reinstall_retained_app(
            &mut self,
            ticket: &Ticket,
            app: &str,
            package: &[u8],
            t: &TrustInput<'_>,
            head: Option<&dyn ActivationHead>,
        ) -> Result<InstalledApp, String> {
            self.check(ticket, "app.reinstall", app)?;
            let tx = self
                .db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| e.to_string())?;
            check_authority(&tx, ticket)?;
            let mut status = installed(&tx, &self.user, app)?;
            let receipt = removal(&tx, &self.user, app)?.ok_or("uninstall receipt missing")?;
            if hash(package) != receipt.digest {
                return Err("reinstall package differs from uninstall receipt".into());
            }
            let store = trust(t)?;
            let verified = pawko_personal_trust::verify(
                &store,
                package,
                "",
                app,
                &HostProfile::new(t.runtime),
                t.approved,
            )?;
            if verified.sha256 != receipt.identity
                || i64::try_from(verified.app.build).ok() != Some(receipt.build)
                || store.accepted_build(app) != Some(verified.app.build)
            {
                return Err("reinstall trust or version mismatch".into());
            }
            if head.is_none() {
                check_install_receipt(
                    &tx,
                    &self.user,
                    app,
                    &receipt.request,
                    &receipt.identity,
                    receipt.build,
                )?;
            }
            if status.installed {
                let stored: (String, Vec<u8>) = tx
                    .query_row(
                        "SELECT request,package FROM current_versions WHERE user=?1 AND app=?2",
                        params![self.user, app],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .map_err(|e| e.to_string())?;
                if stored.0 != receipt.request || stored.1 != package {
                    return Err("installed application differs from reinstall receipt".into());
                }
            } else {
                tx.execute(
                    "INSERT INTO current_versions VALUES (?1,?2,?3,?4,?5,?6)",
                    params![
                        self.user,
                        app,
                        receipt.request,
                        package,
                        receipt.identity,
                        receipt.build
                    ],
                )
                .map_err(|e| e.to_string())?;
            }
            if let Some(head) = head {
                if !table_exists(&tx, "protected_app_removals")? {
                    return Err("protected uninstall receipt missing".into());
                }
                let digest: String = tx
                    .query_row(
                        "SELECT head_digest FROM protected_app_removals WHERE user=?1 AND app=?2 AND generation=?3",
                        params![self.user, app, receipt.generation],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| e.to_string())?
                    .ok_or("protected uninstall receipt missing")?;
                // The existing verifier sees the provisional registration only inside this transaction.
                let actual = confirmed_digest(
                    &tx,
                    ticket,
                    app,
                    &receipt.request,
                    package,
                    &verified,
                    t,
                    head,
                )?;
                if actual != digest {
                    return Err("protected uninstall receipt mismatch".into());
                }
            }
            if !status.installed {
                if tx.execute(
                    "UPDATE app_removals SET restored=1 WHERE user=?1 AND app=?2 AND generation=?3 AND restored=0",
                    params![self.user, app, receipt.generation],
                ).map_err(|e| e.to_string())? != 1 {
                    return Err("uninstall receipt no longer current".into());
                }
                advance(&tx, &self.user, app, false)?;
                status = installed(&tx, &self.user, app)?;
            }
            tx.commit().map_err(|e| e.to_string())?;
            Ok(status)
        }
    }
}
