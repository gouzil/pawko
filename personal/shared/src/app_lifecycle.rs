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
    matches!(action, "app.status" | "app.disable" | "app.reenable")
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
    use crate::{Service, Ticket, check_authority};
    use rusqlite::TransactionBehavior;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct InstalledApp {
        pub build: i64,
        pub disabled: bool,
        pub draft_retained: bool,
        pub startup_unconfirmed: bool,
        pub startup_failed: bool,
    }

    fn installed(db: &Connection, user: &str, app: &str) -> Result<InstalledApp, String> {
        let (build, status): (i64, String) = db
            .query_row(
                "SELECT v.build, r.status FROM current_versions v
                 JOIN requests r ON r.user=v.user AND r.app=v.app AND r.request=v.request
                 WHERE v.user=?1 AND v.app=?2",
                params![user, app],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or("application not installed")?;
        let draft_retained = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM drafts WHERE user=?1 AND app=?2)",
                params![user, app],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(InstalledApp {
            build,
            disabled: state(db, user, app)?.1,
            draft_retained,
            startup_unconfirmed: status == "startup_pending",
            startup_failed: status == "startup_failed",
        })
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
            if !result.disabled {
                tx.execute_batch(
                    "CREATE TABLE IF NOT EXISTS app_lifecycle (
                        user TEXT NOT NULL, app TEXT NOT NULL, generation INTEGER NOT NULL CHECK(generation>0),
                        disabled INTEGER NOT NULL CHECK(disabled IN (0,1)), PRIMARY KEY(user,app))",
                )
                .map_err(|e| e.to_string())?;
                if tx
                    .execute(
                        "INSERT INTO app_lifecycle VALUES (?1,?2,1,1)
                     ON CONFLICT(user,app) DO UPDATE SET disabled=1,generation=generation+1
                     WHERE generation<9223372036854775807",
                        params![self.user, app],
                    )
                    .map_err(|e| e.to_string())?
                    != 1
                {
                    return Err("application generation exhausted".into());
                }
                tx.execute(
                    "DELETE FROM authority_grants WHERE user=?1 AND resource=?2
                     AND action NOT IN ('app.status','app.disable','app.reenable')",
                    params![self.user, app],
                )
                .map_err(|e| e.to_string())?;
                result.disabled = true;
            }
            tx.commit().map_err(|e| e.to_string())?;
            Ok(result)
        }
    }
}
