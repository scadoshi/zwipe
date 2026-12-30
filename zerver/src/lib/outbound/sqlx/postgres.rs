//! PostgreSQL database connection and utilities.
//!
//! Provides connection pool configuration with production-ready defaults
//! and helper traits for detecting constraint violations.

use anyhow::Context;

use crate::outbound::sqlx::auth::reuse::RefreshReuse;
use crate::outbound::sqlx::tune::pool::AddPool;

/// PostgreSQL error code for unique constraint violations (SQLSTATE 23505).
const UNIQUE_CONSTRAINT_VIOLATION_CODE: &str = "23505";

/// PostgreSQL error code for check constraint violations (SQLSTATE 23514).
const CHECK_CONSTRAINT_VIOLATION_CODE: &str = "23514";

/// Connections the pool keeps open while idle.
const MIN_CONNECTIONS: u32 = 2;

/// Most connections the pool opens at once.
const MAX_CONNECTIONS: u32 = 10;

/// How long an unused connection stays open before the pool closes it.
const IDLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

/// How long a caller waits for a free connection before the acquire fails.
const ACQUIRE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// How long one card search statement may run before Postgres cancels it.
/// Searches finish well under a second; the HTTP layer gives up at 30s
/// without stopping the statement, so this is what frees the connection.
const SEARCH_STATEMENT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Extension trait for detecting PostgreSQL constraint violations.
///
/// Allows code to handle specific constraint errors differently from
/// general database errors (e.g., returning 409 Conflict vs 500 Internal).
pub trait IsConstraintViolation {
    /// Returns `true` if this error is a unique constraint violation.
    ///
    /// Useful for detecting duplicate key errors during insert/update.
    fn is_unique_constraint_violation(&self) -> bool;

    /// Returns `true` if this error is a check constraint violation.
    ///
    /// Useful for detecting business rule violations enforced at the database level.
    fn is_check_constraint_violation(&self) -> bool;

    /// Returns `true` if this error is a violation of the constraint named `constraint`.
    fn violates(&self, constraint: &str) -> bool;
}

impl IsConstraintViolation for sqlx::Error {
    fn is_unique_constraint_violation(&self) -> bool {
        if let sqlx::Error::Database(e) = self
            && let Some(code) = e.code()
            && code == UNIQUE_CONSTRAINT_VIOLATION_CODE
        {
            return true;
        }
        false
    }
    fn is_check_constraint_violation(&self) -> bool {
        if let sqlx::Error::Database(e) = self
            && let Some(code) = e.code()
            && code == CHECK_CONSTRAINT_VIOLATION_CODE
        {
            return true;
        }
        false
    }
    fn violates(&self, constraint: &str) -> bool {
        matches!(self, sqlx::Error::Database(e) if e.constraint() == Some(constraint))
    }
}

// == config ==

/// Whether a pool's connections may let Postgres compile a query's expressions to machine code
/// (JIT).
///
/// The request server turns it off: its queries are short, and on them JIT's compile time costs
/// more than the run it speeds up. zervice keeps the server's setting for its long nightly
/// queries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Jit {
    /// Keep the database server's own `jit` setting.
    #[default]
    Keep,
    /// `SET jit = off` on every connection.
    Off,
}

/// PostgreSQL connection pool with production-ready defaults.
///
/// Wraps [`sqlx::postgres::PgPoolOptions`] with sensible defaults:
/// - 2 minimum connections (keeps pool warm)
/// - 10 maximum connections (prevents overloading the database)
/// - 5 minute idle timeout (releases unused connections)
/// - 5 second acquire timeout (fails fast on pool exhaustion)
///
/// Every connection's session is in UTC, and has JIT off when built with [`Jit::Off`].
#[derive(Debug)]
pub struct PostgresPoolOptions(sqlx::postgres::PgPoolOptions);

impl PostgresPoolOptions {
    /// Creates pool options with optimized settings for production workloads, with `jit`.
    pub fn new(jit: Jit) -> Self {
        Self(
            sqlx::postgres::PgPoolOptions::new()
                .min_connections(MIN_CONNECTIONS)
                .max_connections(MAX_CONNECTIONS)
                .idle_timeout(Some(IDLE_TIMEOUT))
                .acquire_timeout(ACQUIRE_TIMEOUT)
                // Pin every connection's session to UTC so NOW(), CURRENT_DATE,
                // and any other clock-derived defaults are deterministic
                // regardless of where the process runs. TIMESTAMP columns
                // store wall-clock values, so this is the only thing keeping
                // them canonically UTC end-to-end.
                .after_connect(move |conn, _meta| {
                    Box::pin(async move {
                        use sqlx::Executor;
                        conn.execute("SET TIME ZONE 'UTC'").await?;
                        match jit {
                            Jit::Keep => {}
                            Jit::Off => {
                                conn.execute("SET jit = off").await?;
                            }
                        }
                        Ok(())
                    })
                }),
        )
    }

    /// Establishes a connection pool to the database at the given URL.
    ///
    /// # Errors
    ///
    /// Returns the [`sqlx::Error`] when the pool cannot connect.
    pub async fn connect(self, path: &str) -> Result<sqlx::postgres::PgPool, sqlx::Error> {
        self.0.connect(path).await
    }
}

// == database connection ==

/// PostgreSQL database adapter with connection pooling.
///
/// Whether zervice's writes are kept: [`Writes::Discard`] is a dry run, which does every write
/// in its transaction and rolls it back, so the counts are real and nothing changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Writes {
    /// Commit each transaction.
    #[default]
    Keep,
    /// Roll each transaction back.
    Discard,
}

/// The primary entry point for database operations. Create one instance
/// at application startup and clone it for each request handler.
#[derive(Debug, Clone)]
pub struct Postgres {
    /// The underlying `SQLx` connection pool.
    pub pool: sqlx::PgPool,
    /// Recent refresh rotations' successors, for the reuse window.
    pub refresh_reuse: RefreshReuse,
    /// How long one card search statement may run before Postgres cancels it.
    pub search_timeout: std::time::Duration,
    /// Whether zervice's writes are kept or rolled back (a dry run).
    pub writes: Writes,
    /// The cards Adds picks from, held between calls. Clones share one copy.
    pub add_pool: AddPool,
}

impl Postgres {
    /// The adapter over an open `pool`, with the default refresh reuse window.
    #[must_use]
    pub fn from_pool(pool: sqlx::PgPool) -> Self {
        Self {
            pool,
            refresh_reuse: RefreshReuse::default(),
            search_timeout: SEARCH_STATEMENT_TIMEOUT,
            writes: Writes::Keep,
            add_pool: AddPool::default(),
        }
    }

    /// The same adapter keeping or discarding zervice's writes.
    #[must_use]
    pub fn with_writes(mut self, writes: Writes) -> Self {
        self.writes = writes;
        self
    }

    /// Ends `tx` as the adapter's [`Writes`] say: committed, or rolled back on a dry run.
    ///
    /// # Errors
    ///
    /// The commit or rollback failing.
    pub async fn finish(
        &self,
        tx: sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<(), sqlx::Error> {
        match self.writes {
            Writes::Keep => tx.commit().await,
            Writes::Discard => tx.rollback().await,
        }
    }

    /// The same adapter with card searches cancelled after `timeout`.
    #[must_use]
    pub fn with_search_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.search_timeout = timeout;
        self
    }

    /// The same adapter with a refresh reuse `window`; zero turns it off.
    #[must_use]
    pub fn with_refresh_reuse_window(mut self, window: chrono::Duration) -> Self {
        self.refresh_reuse = RefreshReuse::new(window);
        self
    }

    /// Creates a new PostgreSQL connection with optimized pool settings and `jit`.
    ///
    /// The initial connect retries for about a minute: a simultaneous
    /// service restart (unattended-upgrades bouncing Postgres and this
    /// process together) is recoverable, not a config error. The error
    /// omits the connection URL because it carries the database password.
    ///
    /// # Errors
    ///
    /// Returns an error if the connection cannot be established within the
    /// retry window.
    pub async fn new(path: &str, jit: Jit) -> anyhow::Result<Self> {
        const ATTEMPTS: u32 = 12;
        const RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(5);
        // Every attempt but the last is followed by a retry.
        let mut retried_attempts = 1..ATTEMPTS;
        let pool = loop {
            match PostgresPoolOptions::new(jit).connect(path).await {
                Ok(pool) => break pool,
                Err(e) => {
                    let Some(attempt) = retried_attempts.next() else {
                        return Err(e).context(format!(
                            "failed to open the database after {ATTEMPTS} attempts"
                        ));
                    };
                    tracing::warn!(
                        "database connect attempt {attempt}/{ATTEMPTS} failed: {e}; retrying in {}s",
                        RETRY_DELAY.as_secs()
                    );
                    tokio::time::sleep(RETRY_DELAY).await;
                }
            }
        };

        Ok(Self::from_pool(pool))
    }
}
