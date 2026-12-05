use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{Database, configure_sqlite_connection, schema};

const SQLITE_HEADER_MAGIC: &[u8; 16] = b"SQLite format 3\0";
const MIN_SQLITE_FILE_BYTES: u64 = 100;
pub const PRE_RESTORE_BACKUP_FILENAME: &str = "pre_restore_backup.db";

#[derive(Default)]
pub(crate) struct RestoreHooks<'a> {
    #[cfg(test)]
    pub on_snapshot: Option<&'a dyn Fn() -> Result<(), String>>,
    #[cfg(test)]
    pub on_promote_snapshot: Option<&'a dyn Fn() -> Result<(), String>>,
    #[cfg(test)]
    pub on_restore_old_snapshot: Option<&'a dyn Fn() -> Result<(), String>>,
    #[cfg(test)]
    pub on_close_conn: Option<&'a dyn Fn() -> Result<(), String>>,
    #[cfg(test)]
    pub on_remove_sidecars: Option<&'a dyn Fn(&Path) -> Result<(), String>>,
    #[cfg(test)]
    pub on_stage_sidecar_index: Option<&'a dyn Fn(&Path, usize) -> Result<(), String>>,
    #[cfg(test)]
    pub on_restore_staged_sidecar: Option<&'a dyn Fn(&Path) -> Result<(), String>>,
    #[cfg(test)]
    pub on_replace_move_prev: Option<&'a dyn Fn() -> Result<(), String>>,
    #[cfg(test)]
    pub on_replace_move_new: Option<&'a dyn Fn() -> Result<(), String>>,
    #[cfg(test)]
    pub on_reopen: Option<&'a dyn Fn() -> Result<(), String>>,
    #[cfg(test)]
    pub on_migration: Option<&'a dyn Fn(&rusqlite::Transaction<'_>) -> Result<(), String>>,
    #[cfg(test)]
    pub on_recovery: Option<&'a dyn Fn() -> Result<(), String>>,
    #[cfg(test)]
    pub on_recovery_remove_sidecars: Option<&'a dyn Fn(&Path) -> Result<(), String>>,
    #[cfg(not(test))]
    pub _phantom: std::marker::PhantomData<&'a ()>,
}

fn sidecar_paths(db_path: &Path) -> [PathBuf; 3] {
    let mut wal = db_path.as_os_str().to_os_string();
    wal.push("-wal");
    let mut shm = db_path.as_os_str().to_os_string();
    shm.push("-shm");
    let mut journal = db_path.as_os_str().to_os_string();
    journal.push("-journal");
    [PathBuf::from(wal), PathBuf::from(shm), PathBuf::from(journal)]
}

fn sidecar_staged_path(sidecar: &Path) -> PathBuf {
    let mut os = sidecar.as_os_str().to_os_string();
    os.push(".stage_tmp");
    PathBuf::from(os)
}

fn remove_file_if_exists(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Failed removing file {:?}: {}", path, e)),
    }
}

fn remove_file_and_sidecars(path: &Path) -> Result<(), String> {
    for sidecar in sidecar_paths(path) {
        remove_file_if_exists(&sidecar)?;
    }
    remove_file_if_exists(path)
}

fn move_file_without_overwrite(from: &Path, to: &Path) -> Result<(), String> {
    if to.exists() {
        return Err(format!(
            "Target path {:?} unexpectedly exists; refusing to overwrite unconfirmed file",
            to
        ));
    }
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            if to.exists() {
                return Err(format!(
                    "Target path {:?} exists; refusing to overwrite during fallback copy",
                    to
                ));
            }
            fs::copy(from, to)
                .map_err(|e| format!("Failed copying {:?} to {:?}: {}", from, to, e))?;
            remove_file_if_exists(from)?;
            Ok(())
        }
    }
}

fn replace_file_safely(from: &Path, to: &Path) -> Result<(), String> {
    remove_file_if_exists(to)?;
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::copy(from, to)
                .map_err(|e| format!("Failed copying {:?} to {:?}: {}", from, to, e))?;
            remove_file_if_exists(from)?;
            Ok(())
        }
    }
}

fn remove_sidecars_for_recovery(db_path: &Path, hooks: &RestoreHooks<'_>) -> Result<(), String> {
    #[cfg(test)]
    if let Some(cb) = hooks.on_recovery_remove_sidecars {
        cb(db_path)?;
    }
    #[cfg(not(test))]
    let _ = hooks;

    for sidecar in sidecar_paths(db_path) {
        remove_file_if_exists(&sidecar)?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct StagedSidecarEntry {
    original: PathBuf,
    staged: PathBuf,
}

struct SidecarStageError {
    message: String,
    moved: Vec<StagedSidecarEntry>,
}

fn stage_sidecars_reversibly(
    db_path: &Path,
    #[allow(unused_variables)] hooks: &RestoreHooks<'_>,
) -> Result<Vec<StagedSidecarEntry>, SidecarStageError> {
    #[cfg(test)]
    if let Some(cb) = hooks.on_remove_sidecars {
        if let Err(e) = cb(db_path) {
            return Err(SidecarStageError {
                message: e,
                moved: Vec::new(),
            });
        }
    }

    let mut moved = Vec::new();
    for (idx, sidecar) in sidecar_paths(db_path).into_iter().enumerate() {
        if !sidecar.exists() {
            continue;
        }
        let staged = sidecar_staged_path(&sidecar);
        if staged.exists() {
            return Err(SidecarStageError {
                message: format!(
                    "Unconfirmed sidecar staging file {:?} already exists; refusing to overwrite",
                    staged
                ),
                moved,
            });
        }

        #[cfg(test)]
        if let Some(cb) = hooks.on_stage_sidecar_index {
            if let Err(e) = cb(&sidecar, idx) {
                return Err(SidecarStageError {
                    message: e,
                    moved,
                });
            }
        }
        #[cfg(not(test))]
        let _ = idx;

        if let Err(e) = move_file_without_overwrite(&sidecar, &staged) {
            return Err(SidecarStageError {
                message: format!("Failed staging sidecar {:?}: {}", sidecar, e),
                moved,
            });
        }
        moved.push(StagedSidecarEntry {
            original: sidecar,
            staged,
        });
    }

    Ok(moved)
}

fn restore_staged_sidecars(
    moved: &[StagedSidecarEntry],
    hooks: &RestoreHooks<'_>,
) -> Result<(), String> {
    for entry in moved.iter().rev() {
        if !entry.staged.exists() {
            continue;
        }
        #[cfg(test)]
        if let Some(cb) = hooks.on_restore_staged_sidecar {
            cb(&entry.staged)?;
        }
        #[cfg(not(test))]
        let _ = hooks;

        if entry.original.exists() {
            return Err(format!(
                "Cannot restore sidecar {:?}: destination unexpectedly already exists",
                entry.original
            ));
        }
        move_file_without_overwrite(&entry.staged, &entry.original)?;
    }
    Ok(())
}

struct StagingPaths {
    pre_restore: PathBuf,
    pre_restore_old_tmp: PathBuf,
    snapshot_tmp: PathBuf,
    staged_src_tmp: PathBuf,
    db_prev_tmp: PathBuf,
    db_new_tmp: PathBuf,
    recovery_tmp: PathBuf,
    sidecar_stage_files: [PathBuf; 3],
}

impl StagingPaths {
    fn new(db_path: &Path, snapshot_dir: &Path) -> Self {
        let mut prev_os = db_path.as_os_str().to_os_string();
        prev_os.push(".prev_tmp");
        let mut new_os = db_path.as_os_str().to_os_string();
        new_os.push(".new_tmp");
        let mut rec_os = db_path.as_os_str().to_os_string();
        rec_os.push(".recovery_tmp");

        let sidecars = sidecar_paths(db_path);
        let sidecar_stage_files = [
            sidecar_staged_path(&sidecars[0]),
            sidecar_staged_path(&sidecars[1]),
            sidecar_staged_path(&sidecars[2]),
        ];

        Self {
            pre_restore: snapshot_dir.join(PRE_RESTORE_BACKUP_FILENAME),
            pre_restore_old_tmp: snapshot_dir.join("pre_restore_backup.db.old_tmp"),
            snapshot_tmp: snapshot_dir.join("pre_restore_snapshot.tmp"),
            staged_src_tmp: snapshot_dir.join("restore_staged_src.tmp"),
            db_prev_tmp: PathBuf::from(prev_os),
            db_new_tmp: PathBuf::from(new_os),
            recovery_tmp: PathBuf::from(rec_os),
            sidecar_stage_files,
        }
    }

    /// Reconciles pre-existing snapshot / `.old_tmp` state safely without sacrificing
    /// a sole remaining valid snapshot or overwriting a valid `pre_restore_backup.db`.
    fn reconcile_existing_snapshots(&self) {
        let pre_restore_valid =
            self.pre_restore.exists() && validate_backup_source(&self.pre_restore).is_ok();

        if pre_restore_valid {
            if self.pre_restore_old_tmp.exists() {
                let _ = remove_file_and_sidecars(&self.pre_restore_old_tmp);
            }
            return;
        }

        if self.pre_restore_old_tmp.exists()
            && validate_backup_source(&self.pre_restore_old_tmp).is_ok()
        {
            for sidecar in sidecar_paths(&self.pre_restore) {
                let _ = remove_file_if_exists(&sidecar);
            }
            let _ = replace_file_safely(&self.pre_restore_old_tmp, &self.pre_restore);
        }
    }

    /// Cleans transient staging artifacts while NEVER deleting `pre_restore_old_tmp`
    /// unless `pre_restore_backup.db` is verified present and valid on disk.
    fn clean_transient_files(&self) {
        if self.pre_restore.exists()
            && validate_backup_source(&self.pre_restore).is_ok()
            && self.pre_restore_old_tmp.exists()
        {
            let _ = remove_file_and_sidecars(&self.pre_restore_old_tmp);
        }

        let _ = remove_file_and_sidecars(&self.snapshot_tmp);
        let _ = remove_file_and_sidecars(&self.staged_src_tmp);
        let _ = remove_file_and_sidecars(&self.db_prev_tmp);
        let _ = remove_file_and_sidecars(&self.db_new_tmp);
        let _ = remove_file_and_sidecars(&self.recovery_tmp);
        for staged_sidecar in &self.sidecar_stage_files {
            let _ = remove_file_if_exists(staged_sidecar);
        }
    }
}

fn is_same_file_path(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

/// Validates a candidate SQLite backup file strictly read-only without modifying it
/// or touching the active database connection.
pub fn validate_backup_source(src: &Path) -> Result<(), String> {
    if !src.exists() || !src.is_file() {
        return Err(format!("Backup file not found: {:?}", src));
    }

    let meta = fs::metadata(src).map_err(|e| format!("Cannot read backup metadata: {}", e))?;
    if meta.len() < MIN_SQLITE_FILE_BYTES {
        return Err(format!(
            "Invalid backup database file: file is too small ({} bytes) to be SQLite",
            meta.len()
        ));
    }

    let mut header = [0u8; 16];
    {
        let mut f = fs::File::open(src)
            .map_err(|e| format!("Cannot open backup file for verification: {}", e))?;
        f.read_exact(&mut header)
            .map_err(|e| format!("Cannot read SQLite header from backup: {}", e))?;
    }
    if &header != SQLITE_HEADER_MAGIC {
        return Err("Invalid backup database file: missing SQLite format 3 header".to_string());
    }

    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(src, flags)
        .map_err(|e| format!("Invalid backup database file: {}", e))?;

    let mut check_stmt = conn
        .prepare("PRAGMA quick_check")
        .map_err(|e| format!("Backup quick_check prepare failed: {}", e))?;
    let rows = check_stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("Backup quick_check query failed: {}", e))?;

    let mut saw_row = false;
    for row in rows {
        let msg = row.map_err(|e| format!("Backup quick_check read error: {}", e))?;
        saw_row = true;
        if !msg.eq_ignore_ascii_case("ok") {
            return Err(format!("Corrupt SQLite backup failed quick_check: {}", msg));
        }
    }
    if !saw_row {
        return Err("Backup quick_check returned no result".to_string());
    }

    let tracks_exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'tracks'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("Failed checking required tables in backup: {}", e))?;
    if tracks_exists == 0 {
        return Err("Backup database is missing required core table 'tracks'".to_string());
    }

    let user_version: i32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|e| format!("Failed reading backup PRAGMA user_version: {}", e))?;

    match user_version {
        0 => schema::verify_v0_schema(&conn)
            .map_err(|e| format!("Incompatible V0 backup schema: {}", e))?,
        v if v == schema::CURRENT_SCHEMA_VERSION => schema::verify_v1_schema(&conn)
            .map_err(|e| format!("Incompatible V1 backup schema: {}", e))?,
        other => {
            return Err(format!(
                "Incompatible backup schema version: {} (expected 0..={})",
                other,
                schema::CURRENT_SCHEMA_VERSION
            ));
        }
    }

    Ok(())
}

fn create_pre_restore_snapshot(
    live_conn: &Connection,
    paths: &StagingPaths,
    #[allow(unused_variables)] hooks: &RestoreHooks<'_>,
) -> Result<(), String> {
    #[cfg(test)]
    if let Some(cb) = hooks.on_snapshot {
        cb()?;
    }

    paths.reconcile_existing_snapshots();
    remove_file_and_sidecars(&paths.snapshot_tmp)?;

    // Ensure snapshot is a self-contained single-file SQLite database containing all committed WAL transactions
    {
        let mut snap_conn = Connection::open(&paths.snapshot_tmp)
            .map_err(|e| format!("Failed creating snapshot database: {}", e))?;
        snap_conn
            .execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;")
            .map_err(|e| format!("Failed configuring snapshot journal mode: {}", e))?;

        let backup = rusqlite::backup::Backup::new(live_conn, &mut snap_conn)
            .map_err(|e| format!("Failed initializing SQLite Online Backup API: {}", e))?;
        backup
            .run_to_completion(256, Duration::ZERO, None)
            .map_err(|e| format!("SQLite Online Backup API snapshot failed: {}", e))?;
        drop(backup);

        snap_conn
            .close()
            .map_err(|(_, e)| format!("Failed closing pre-restore snapshot: {}", e))?;
    }

    for sidecar in sidecar_paths(&paths.snapshot_tmp) {
        remove_file_if_exists(&sidecar)?;
    }

    validate_backup_source(&paths.snapshot_tmp)
        .map_err(|e| format!("Created pre-restore snapshot failed verification: {}", e))?;

    for sidecar in sidecar_paths(&paths.pre_restore) {
        remove_file_if_exists(&sidecar)?;
    }

    let had_valid_pre_restore =
        paths.pre_restore.exists() && validate_backup_source(&paths.pre_restore).is_ok();
    if had_valid_pre_restore {
        remove_file_and_sidecars(&paths.pre_restore_old_tmp)?;
        replace_file_safely(&paths.pre_restore, &paths.pre_restore_old_tmp)?;
    }

    let promote_res: Result<(), String> = (|| {
        #[cfg(test)]
        if let Some(cb) = hooks.on_promote_snapshot {
            cb()?;
        }
        replace_file_safely(&paths.snapshot_tmp, &paths.pre_restore)
    })();

    if let Err(e) = promote_res {
        // Attempt to restore previous snapshot from `.old_tmp` without overwriting anything valid
        if paths.pre_restore_old_tmp.exists() && !paths.pre_restore.exists() {
            let restore_old_res: Result<(), String> = (|| {
                #[cfg(test)]
                if let Some(cb) = hooks.on_restore_old_snapshot {
                    cb()?;
                }
                replace_file_safely(&paths.pre_restore_old_tmp, &paths.pre_restore)
            })();
            if let Err(restore_old_err) = restore_old_res {
                return Err(format!(
                    "Failed promoting pre-restore snapshot ({}) AND failed restoring previous snapshot ({}); old snapshot preserved at {:?}",
                    e, restore_old_err, paths.pre_restore_old_tmp
                ));
            }
        }
        return Err(format!("Failed promoting pre-restore snapshot: {}", e));
    }

    if paths.pre_restore.exists() && validate_backup_source(&paths.pre_restore).is_ok() {
        let _ = remove_file_and_sidecars(&paths.pre_restore_old_tmp);
    }
    Ok(())
}

fn open_configured_and_migrate(
    db_path: &Path,
    #[allow(unused_variables)] hooks: &RestoreHooks<'_>,
) -> Result<Connection, String> {
    #[cfg(test)]
    if let Some(cb) = hooks.on_reopen {
        cb()?;
    }

    let mut conn =
        Connection::open(db_path).map_err(|e| format!("Failed opening database {:?}: {}", db_path, e))?;

    if let Err(e) = configure_sqlite_connection(&conn) {
        let _ = conn.close();
        return Err(format!("Failed restoring SQLite PRAGMAs: {}", e));
    }

    #[cfg(test)]
    let migrate_res = match hooks.on_migration {
        Some(cb) => schema::initialize_and_migrate_with_hook(&mut conn, cb),
        None => schema::initialize_and_migrate(&mut conn),
    };
    #[cfg(not(test))]
    let migrate_res = {
        let _ = hooks;
        schema::initialize_and_migrate(&mut conn)
    };

    if let Err(e) = migrate_res {
        let _ = conn.close();
        return Err(format!("Database schema migration failed: {}", e));
    }

    Ok(conn)
}

fn recover_from_snapshot(
    db_path: &Path,
    paths: &StagingPaths,
    db_was_modified: bool,
    hooks: &RestoreHooks<'_>,
) -> Result<Connection, String> {
    #[cfg(test)]
    if let Some(cb) = hooks.on_recovery {
        cb()?;
    }

    if db_was_modified {
        remove_sidecars_for_recovery(db_path, hooks)
            .map_err(|e| format!("Recovery sidecar cleanup failed: {}", e))?;

        if !paths.pre_restore.exists() {
            return Err("Recovery failed: pre-restore snapshot is missing".to_string());
        }
        remove_file_and_sidecars(&paths.recovery_tmp)?;
        fs::copy(&paths.pre_restore, &paths.recovery_tmp).map_err(|e| {
            format!(
                "Failed staging pre-restore snapshot {:?} for recovery: {}",
                paths.pre_restore, e
            )
        })?;
        replace_file_safely(&paths.recovery_tmp, db_path)
            .map_err(|e| format!("Failed restoring database from pre-restore snapshot: {}", e))?;

        remove_sidecars_for_recovery(db_path, hooks)
            .map_err(|e| format!("Post-recovery sidecar cleanup failed: {}", e))?;
    }

    // When `db_was_modified == false`, NEVER touch or delete `-wal`/`-shm`/`-journal`!
    // Reopen original database together with its intact (or cleanly rolled-back) sidecars.
    let mut rec_conn = Connection::open(db_path)
        .map_err(|e| format!("Failed reopening recovered database {:?}: {}", db_path, e))?;
    if let Err(e) = configure_sqlite_connection(&rec_conn) {
        let _ = rec_conn.close();
        return Err(format!("Failed configuring recovered database PRAGMAs: {}", e));
    }
    if let Err(e) = schema::initialize_and_migrate(&mut rec_conn) {
        let _ = rec_conn.close();
        return Err(format!("Recovered database failed schema verification: {}", e));
    }

    Ok(rec_conn)
}

pub(crate) fn restore_from_backup_with_hooks(
    db: &Database,
    backup_path: &Path,
    snapshot_dir: &Path,
    hooks: RestoreHooks<'_>,
) -> Result<String, String> {
    // 1. Read-only validation BEFORE locking/touching active connection
    validate_backup_source(backup_path)?;

    if is_same_file_path(backup_path, &db.db_path) {
        return Err("Backup source cannot be the active database file".to_string());
    }

    // 2. Respect canonical lock ordering: artist_rebuild_mutex -> conn -> artist_cache
    let _rebuild_guard = db.artist_rebuild_mutex.lock().unwrap();
    let mut conn_guard = db.conn.lock().unwrap();

    if conn_guard.is_none() {
        return Err(
            "Database connection is unavailable after a previous failed restore; pre_restore_backup.db is preserved on disk."
                .to_string(),
        );
    }

    fs::create_dir_all(snapshot_dir)
        .map_err(|e| format!("Cannot create snapshot directory {:?}: {}", snapshot_dir, e))?;

    let paths = StagingPaths::new(&db.db_path, snapshot_dir);
    paths.reconcile_existing_snapshots();
    paths.clean_transient_files();

    // Stage validated backup source BEFORE rotating pre_restore_backup.db (supports restoring from pre_restore_backup.db)
    if let Err(e) = fs::copy(backup_path, &paths.staged_src_tmp) {
        paths.clean_transient_files();
        return Err(format!("Failed staging backup source: {}", e));
    }

    // 3. Build WAL-consistent pre-restore snapshot while holding exclusive connection lock
    {
        let live_conn = conn_guard
            .as_ref()
            .expect("conn_guard verified Some above");
        if let Err(e) = create_pre_restore_snapshot(live_conn, &paths, &hooks) {
            paths.clean_transient_files();
            return Err(format!("Failed creating pre-restore safety snapshot: {}", e));
        }
    }

    // 4. Close existing SQLite connection explicitly
    let old_conn = conn_guard.take().expect("conn_guard verified Some above");
    #[cfg(test)]
    if let Some(cb) = hooks.on_close_conn {
        if let Err(err) = cb() {
            *conn_guard = Some(old_conn);
            paths.clean_transient_files();
            return Err(format!("Cannot safely close active database connection: {}", err));
        }
    }

    if let Err((returned_conn, err)) = old_conn.close() {
        *conn_guard = Some(returned_conn);
        paths.clean_transient_files();
        return Err(format!(
            "Cannot safely close active database connection before restore: {}",
            err
        ));
    }

    // From this point on, `conn_guard` holds `None` until either Stage 7 succeeds OR recovery succeeds.
    // Never mask failures with `Connection::open_in_memory()`.

    // 5. Reversibly stage WAL/SHM/journal sidecars on db_path
    let staged_sidecars = match stage_sidecars_reversibly(&db.db_path, &hooks) {
        Ok(moved) => moved,
        Err(stage_err) => {
            if stage_err.moved.is_empty() {
                return finish_with_recovery(
                    db,
                    &mut conn_guard,
                    &paths,
                    false,
                    stage_err.message,
                    &hooks,
                );
            }
            return match restore_staged_sidecars(&stage_err.moved, &hooks) {
                Ok(()) => finish_with_recovery(
                    db,
                    &mut conn_guard,
                    &paths,
                    false,
                    stage_err.message,
                    &hooks,
                ),
                Err(rb_err) => finish_with_recovery(
                    db,
                    &mut conn_guard,
                    &paths,
                    true,
                    format!(
                        "{}; sidecar rollback also failed ({})",
                        stage_err.message, rb_err
                    ),
                    &hooks,
                ),
            };
        }
    };

    // Helper closure for failures occurring BEFORE `db.db_path` itself has been replaced
    let recover_pre_db_replace =
        |conn_guard: &mut std::sync::MutexGuard<'_, Option<Connection>>, cause: String| {
            match restore_staged_sidecars(&staged_sidecars, &hooks) {
                Ok(()) => finish_with_recovery(db, conn_guard, &paths, false, cause, &hooks),
                Err(rb_err) => finish_with_recovery(
                    db,
                    conn_guard,
                    &paths,
                    true,
                    format!("{}; sidecar rollback failed ({})", cause, rb_err),
                    &hooks,
                ),
            }
        };

    // 6. Stage replacement file and replace db_path
    if let Err(copy_err) = fs::copy(&paths.staged_src_tmp, &paths.db_new_tmp) {
        return recover_pre_db_replace(
            &mut conn_guard,
            format!("Failed preparing replacement DB file: {}", copy_err),
        );
    }

    #[cfg(test)]
    if let Some(cb) = hooks.on_replace_move_prev {
        if let Err(err) = cb() {
            return recover_pre_db_replace(&mut conn_guard, err);
        }
    }

    if db.db_path.exists() {
        if let Err(move_prev_err) = replace_file_safely(&db.db_path, &paths.db_prev_tmp) {
            return recover_pre_db_replace(
                &mut conn_guard,
                format!("Failed moving active database aside before replace: {}", move_prev_err),
            );
        }
    }

    #[cfg(test)]
    if let Some(cb) = hooks.on_replace_move_new {
        if let Err(err) = cb() {
            return finish_with_recovery(db, &mut conn_guard, &paths, true, err, &hooks);
        }
    }

    if let Err(move_new_err) = replace_file_safely(&paths.db_new_tmp, &db.db_path) {
        return finish_with_recovery(
            db,
            &mut conn_guard,
            &paths,
            true,
            format!("Failed replacing database file: {}", move_new_err),
            &hooks,
        );
    }

    // 7. Reopen connection, restore PRAGMAs, run migrations
    match open_configured_and_migrate(&db.db_path, &hooks) {
        Ok(new_conn) => {
            *conn_guard = Some(new_conn);
            paths.clean_transient_files();
            db.invalidate_library_cache();
            Ok("Restore completed successfully".to_string())
        }
        Err(reopen_err) => {
            finish_with_recovery(db, &mut conn_guard, &paths, true, reopen_err, &hooks)
        }
    }
}

fn finish_with_recovery(
    db: &Database,
    conn_guard: &mut std::sync::MutexGuard<'_, Option<Connection>>,
    paths: &StagingPaths,
    db_was_modified: bool,
    original_err: String,
    hooks: &RestoreHooks<'_>,
) -> Result<String, String> {
    match recover_from_snapshot(&db.db_path, paths, db_was_modified, hooks) {
        Ok(rec_conn) => {
            **conn_guard = Some(rec_conn);
            paths.clean_transient_files();
            db.invalidate_library_cache();
            Err(format!(
                "Database restore failed ({}); original database restored safely",
                original_err
            ))
        }
        Err(rec_err) => {
            // Leave **conn_guard as None so general DB operations refuse to run cleanly!
            // Preserve pre_restore_backup.db, pre_restore_backup.db.old_tmp, and staged sidecars for manual recovery.
            let _ = remove_file_and_sidecars(&paths.staged_src_tmp);
            let _ = remove_file_and_sidecars(&paths.db_new_tmp);
            let _ = remove_file_and_sidecars(&paths.recovery_tmp);
            db.invalidate_library_cache();
            Err(format!(
                "CRITICAL: Database restore failed ({}) AND recovery failed ({}). Database connection is marked unavailable; pre_restore_backup.db has been preserved.",
                original_err, rec_err
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Track;
    use std::sync::atomic::Ordering;
    use uuid::Uuid;

    fn make_isolated_dir(label: &str) -> PathBuf {
        let base_tmp = std::env::temp_dir();
        let dir = base_tmp.join(format!("msm_a1_restore_{}_{}", label, Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let lower = dir.to_string_lossy().to_lowercase();
        assert!(!lower.contains("com.musicstudio.manager"));
        dir
    }

    fn make_track(id: &str, title: &str, artist: Option<&str>, path: &str) -> Track {
        let now = chrono::Local::now().to_rfc3339();
        Track {
            id: id.to_string(),
            title: title.to_string(),
            artist: artist.map(|s| s.to_string()),
            album: Some("Test Album".to_string()),
            album_artist: artist.map(|s| s.to_string()),
            track_number: Some(1),
            track_total: Some(1),
            disc_number: Some(1),
            disc_total: Some(1),
            release_year: Some(2024),
            release_date: Some("2024-01-01".to_string()),
            duration_ms: 180_000,
            file_path: path.to_string(),
            file_size: 4096,
            file_modified_time_ms: Some(1_700_000_000_000),
            metadata_scanned_at: Some(now.clone()),
            sha256: format!("sha_{}", id),
            format: "FLAC".to_string(),
            sample_rate: Some(44100),
            bit_depth: Some(16),
            channels: Some(2),
            bitrate: None,
            material_type: "一般歌曲".to_string(),
            source: "個人收藏".to_string(),
            license_type: "個人使用".to_string(),
            license_url: None,
            license_proof: None,
            ai_tool: None,
            ai_prompt: None,
            ai_date: None,
            rating: 0,
            notes: None,
            status: "normal".to_string(),
            primary_version_id: None,
            waveform_data: None,
            cover_path: None,
            lyrics: None,
            play_count: 0,
            last_played_at: None,
            created_at: now.clone(),
            updated_at: now,
            tags: Vec::new(),
            is_favorite: false,
        }
    }

    fn create_clean_backup_from_db(db: &Database, out_path: &Path) {
        let live_conn = db.lock_conn().unwrap();
        let mut dst = Connection::open(out_path).unwrap();
        dst.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;")
            .unwrap();
        let backup = rusqlite::backup::Backup::new(&live_conn, &mut dst).unwrap();
        backup.run_to_completion(256, Duration::ZERO, None).unwrap();
        drop(backup);
        dst.close().unwrap();
    }

    fn seed_backup_file(dir: &Path, filename: &str, tracks: &[Track]) -> PathBuf {
        let seed_dir = dir.join(format!("seed_{}", Uuid::new_v4()));
        let db = Database::new(&seed_dir).unwrap();
        for t in tracks {
            db.insert_or_update_track(t).unwrap();
        }
        let out_path = dir.join(filename);
        create_clean_backup_from_db(&db, &out_path);
        drop(db);
        fs::remove_dir_all(&seed_dir).ok();
        out_path
    }

    fn build_valid_v0_backup_with_track(dir: &Path, filename: &str, track_id: &str) -> PathBuf {
        let v0_backup = dir.join(filename);
        let c = Connection::open(&v0_backup).unwrap();
        c.execute_batch(schema::SCHEMA_SQL).unwrap();
        c.execute(
            "INSERT INTO tracks (id, title, duration_ms, file_path, file_size, sha256, format, created_at, updated_at)
             VALUES (?1, 'Backup Track', 1000, 'D:\\B\\1.mp3', 100, 'sha', 'MP3', '2024', '2024')",
            rusqlite::params![track_id],
        )
        .unwrap();
        c.close().unwrap();
        v0_backup
    }

    fn read_track_ids_readonly(sqlite_path: &Path) -> Vec<String> {
        let c = Connection::open_with_flags(sqlite_path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let mut stmt = c.prepare("SELECT id FROM tracks ORDER BY id").unwrap();
        stmt.query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect()
    }

    fn setup_wal_only_track(dir: &Path, db_dir: &Path) -> (Database, PathBuf) {
        let db = Database::new(db_dir).unwrap();
        db.insert_or_update_track(&make_track(
            "t_base",
            "Base",
            Some("Artist Base"),
            r"D:\T\base.flac",
        ))
        .unwrap();

        // Flush `t_base` into main `.db`, then disable autocheckpoint so `t_wal_only` stays strictly in `-wal`
        {
            let conn = db.lock_conn().unwrap();
            let _: (i32, i32, i32) = conn
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .unwrap();
            conn.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
        }

        let read_pin =
            Connection::open_with_flags(&db.db_path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        read_pin.execute("BEGIN DEFERRED", []).unwrap();
        let _: i64 = read_pin
            .query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))
            .unwrap();

        db.insert_or_update_track(&make_track(
            "t_wal_only",
            "Committed WAL Track",
            Some("Artist WAL"),
            r"D:\T\wal.flac",
        ))
        .unwrap();

        let wal_path = sidecar_paths(&db.db_path)[0].clone();
        assert!(wal_path.exists());
        assert!(fs::metadata(&wal_path).unwrap().len() > 0);
        drop(read_pin);

        let raw_copy_check = dir.join(format!("raw_copy_check_{}.db", Uuid::new_v4()));
        fs::copy(&db.db_path, &raw_copy_check).unwrap();
        let raw_ids = read_track_ids_readonly(&raw_copy_check);
        assert_eq!(raw_ids, vec!["t_base".to_string()]);
        fs::remove_file(&raw_copy_check).ok();

        (db, wal_path)
    }

    fn assert_live_db_has_exact_ids_and_is_writable(
        db: &Database,
        expected_ids: &[&str],
        write_id: &str,
    ) {
        assert!(db.is_connection_available());
        let tracks = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        let mut actual_ids: Vec<&str> = tracks.iter().map(|t| t.id.as_str()).collect();
        actual_ids.sort();
        let mut sorted_expected = expected_ids.to_vec();
        sorted_expected.sort();
        assert_eq!(actual_ids, sorted_expected);

        db.insert_or_update_track(&make_track(
            write_id,
            "Post Check Write",
            Some("Writer"),
            &format!(r"D:\T\{}.flac", write_id),
        ))
        .unwrap();
        db.delete_track(write_id).unwrap();
    }

    // ── Baseline Real FS / SQLite Scenarios ─────────────────────────────────

    #[test]
    fn a1_01_normal_backup_restore_and_cache_invalidation() {
        let dir = make_isolated_dir("01_normal");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();

        db.insert_or_update_track(&make_track(
            "t_old",
            "Old Track",
            Some("Artist Old"),
            r"D:\T\old.flac",
        ))
        .unwrap();
        let backup_a = dir.join("backup_a.db");
        create_clean_backup_from_db(&db, &backup_a);

        db.delete_track("t_old").unwrap();
        db.insert_or_update_track(&make_track(
            "t_new",
            "New Track",
            Some("Artist New"),
            r"D:\T\new.flac",
        ))
        .unwrap();
        let before_artists = db.get_artists_paged(None, None, None, 0, 50).unwrap();
        assert_eq!(before_artists.items[0].name, "Artist New");
        let epoch_before = db.cache_epoch.load(Ordering::SeqCst);

        let res = restore_from_backup_with_hooks(&db, &backup_a, &db_dir, RestoreHooks::default());
        assert!(res.is_ok(), "restore failed: {:?}", res);

        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_old"], "t_write_01");

        let after_artists = db.get_artists_paged(None, None, None, 0, 50).unwrap();
        assert_eq!(after_artists.items.len(), 1);
        assert_eq!(after_artists.items[0].name, "Artist Old");
        assert!(db.cache_epoch.load(Ordering::SeqCst) > epoch_before);

        let pre_restore = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        assert!(pre_restore.exists());
        assert_eq!(read_track_ids_readonly(&pre_restore), vec!["t_new".to_string()]);

        {
            let conn = db.lock_conn().unwrap();
            let fk: i64 = conn.pragma_query_value(None, "foreign_keys", |r| r.get(0)).unwrap();
            let jm: String = conn.pragma_query_value(None, "journal_mode", |r| r.get(0)).unwrap();
            assert_eq!(fk, 1);
            assert_eq!(jm.to_lowercase(), "wal");
        }

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_02_and_17_consecutive_restores_and_stale_temp_artifacts_no_data_loss() {
        let dir = make_isolated_dir("02_17_consecutive");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();

        let backup_1 = seed_backup_file(
            &dir,
            "b1.db",
            &[make_track("t1", "Track 1", Some("Artist 1"), r"D:\T\1.flac")],
        );
        let backup_2 = seed_backup_file(
            &dir,
            "b2.db",
            &[make_track("t2", "Track 2", Some("Artist 2"), r"D:\T\2.flac")],
        );

        let staging = StagingPaths::new(&db.db_path, &db_dir);
        fs::write(&staging.snapshot_tmp, b"stale tmp").unwrap();
        fs::write(&staging.db_prev_tmp, b"stale prev").unwrap();
        fs::write(&staging.db_new_tmp, b"stale new").unwrap();
        fs::write(&staging.staged_src_tmp, b"stale staged").unwrap();
        fs::write(&staging.pre_restore_old_tmp, b"stale old").unwrap();
        for sc_stage in &staging.sidecar_stage_files {
            fs::write(sc_stage, b"stale sidecar stage").unwrap();
        }

        db.insert_or_update_track(&make_track("t0", "Track 0", Some("Artist 0"), r"D:\T\0.flac"))
            .unwrap();

        restore_from_backup_with_hooks(&db, &backup_1, &db_dir, RestoreHooks::default()).unwrap();
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t1"], "t_w1");

        db.insert_or_update_track(&make_track(
            "t1_extra",
            "Extra Track",
            Some("Artist 1B"),
            r"D:\T\1b.flac",
        ))
        .unwrap();

        restore_from_backup_with_hooks(&db, &backup_2, &db_dir, RestoreHooks::default()).unwrap();
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t2"], "t_w2");

        let pre_restore_path = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        restore_from_backup_with_hooks(&db, &pre_restore_path, &db_dir, RestoreHooks::default())
            .unwrap();
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t1", "t1_extra"], "t_w3");

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_04_05_06_07_09_invalid_backups_never_touch_live_db() {
        let dir = make_isolated_dir("04_07_validation");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();

        db.insert_or_update_track(&make_track(
            "t_safe",
            "Safe Track",
            Some("Safe Artist"),
            r"D:\T\safe.flac",
        ))
        .unwrap();
        let pre_restore_path = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        assert!(!pre_restore_path.exists());

        let txt_path = dir.join("not_sqlite.db");
        fs::write(&txt_path, vec![b'X'; 512]).unwrap();
        let tiny_path = dir.join("empty.db");
        fs::write(&tiny_path, b"").unwrap();
        assert!(
            restore_from_backup_with_hooks(&db, &txt_path, &db_dir, RestoreHooks::default())
                .unwrap_err()
                .contains("SQLite format 3")
        );
        assert!(
            restore_from_backup_with_hooks(&db, &tiny_path, &db_dir, RestoreHooks::default())
                .unwrap_err()
                .contains("too small")
        );

        let corrupt_path = dir.join("corrupt.db");
        let mut corrupt_bytes = vec![0u8; 4096];
        corrupt_bytes[..16].copy_from_slice(SQLITE_HEADER_MAGIC);
        corrupt_bytes[16..32].copy_from_slice(&[0xFF; 16]);
        fs::write(&corrupt_path, corrupt_bytes).unwrap();
        let corrupt_err =
            restore_from_backup_with_hooks(&db, &corrupt_path, &db_dir, RestoreHooks::default())
                .unwrap_err();
        assert!(
            corrupt_err.contains("quick_check") || corrupt_err.contains("Invalid backup"),
            "unexpected error: {}",
            corrupt_err
        );

        let missing_table_path = dir.join("no_tracks.db");
        {
            let c = Connection::open(&missing_table_path).unwrap();
            c.execute("CREATE TABLE other (id INTEGER PRIMARY KEY)", [])
                .unwrap();
            c.close().unwrap();
        }
        assert!(
            restore_from_backup_with_hooks(
                &db,
                &missing_table_path,
                &db_dir,
                RestoreHooks::default(),
            )
            .unwrap_err()
            .contains("tracks")
        );

        let bad_ver_path = seed_backup_file(&dir, "bad_ver.db", &[]);
        {
            let c = Connection::open(&bad_ver_path).unwrap();
            c.pragma_update(None, "user_version", 99).unwrap();
            c.close().unwrap();
        }
        assert!(
            restore_from_backup_with_hooks(&db, &bad_ver_path, &db_dir, RestoreHooks::default())
                .unwrap_err()
                .contains("schema version")
        );

        let bad_v1_path = dir.join("bad_v1_cols.db");
        {
            let c = Connection::open(&bad_v1_path).unwrap();
            c.execute_batch(schema::SCHEMA_SQL).unwrap();
            c.pragma_update(None, "user_version", 1).unwrap();
            c.close().unwrap();
        }
        assert!(
            restore_from_backup_with_hooks(&db, &bad_v1_path, &db_dir, RestoreHooks::default())
                .unwrap_err()
                .contains("Incompatible V1")
        );

        assert!(
            restore_from_backup_with_hooks(&db, &db.db_path, &db_dir, RestoreHooks::default())
                .unwrap_err()
                .contains("active database file")
        );

        assert!(!pre_restore_path.exists());
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_safe"], "t_write_09");

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_08_uncheckpointed_wal_preserved_in_snapshot_and_recovery() {
        let dir = make_isolated_dir("08_wal");
        let db_dir = dir.join("live");
        let (db, _wal) = setup_wal_only_track(&dir, &db_dir);
        let valid_v0 = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");

        let res = restore_from_backup_with_hooks(
            &db,
            &valid_v0,
            &db_dir,
            RestoreHooks {
                on_reopen: Some(&|| Err("Simulated reopen I/O failure".to_string())),
                ..Default::default()
            },
        );
        let err = res.unwrap_err();
        assert!(err.contains("Simulated reopen I/O failure"));

        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_base", "t_wal_only"], "t_w08");
        let snap_ids = read_track_ids_readonly(&db_dir.join(PRE_RESTORE_BACKUP_FILENAME));
        assert_eq!(
            snap_ids,
            vec!["t_base".to_string(), "t_wal_only".to_string()]
        );

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    // ── A1-F1 Specific Sidecar Staging & No-Unconditional-Delete Tests ──────

    #[test]
    fn a1_f1_sidecar_first_failure_with_persistent_lock_keeps_wal_and_connection_alive() {
        let dir = make_isolated_dir("f1_first_fail_locked");
        let db_dir = dir.join("live");
        let (db, _wal) = setup_wal_only_track(&dir, &db_dir);
        let valid_v0 = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");

        // Fault injection: sidecar removal/staging fails immediately AND recovery sidecar cleanup is also locked!
        // Because db_was_modified == false, recovery MUST NOT invoke sidecar deletion and MUST reopen DB + WAL safely.
        let res = restore_from_backup_with_hooks(
            &db,
            &valid_v0,
            &db_dir,
            RestoreHooks {
                on_remove_sidecars: Some(&|_| Err("Simulated locked sidecar step 5".to_string())),
                on_recovery_remove_sidecars: Some(&|_| {
                    Err("Simulated persistent sidecar lock".to_string())
                }),
                ..Default::default()
            },
        );
        let err = res.unwrap_err();
        assert!(err.contains("Simulated locked sidecar step 5"));
        assert!(!err.contains("CRITICAL"));

        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_base", "t_wal_only"], "t_w_f1a");
        assert!(db_dir.join(PRE_RESTORE_BACKUP_FILENAME).exists());
        assert_eq!(
            read_track_ids_readonly(&db_dir.join(PRE_RESTORE_BACKUP_FILENAME)),
            vec!["t_base".to_string(), "t_wal_only".to_string()]
        );

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_f1_partial_sidecar_moved_then_later_failure_restores_sidecars_and_wal() {
        // Keep an active read handle across `old_conn.close()` and release it inside `on_remove_sidecars`
        // so SQLite preserves real `-wal` (containing `t_wal_only`) + `-shm` on disk entering Stage 5.
        let pin_wal_and_shm = |db_path: &Path| {
            let pin =
                Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
            pin.execute("BEGIN DEFERRED", []).unwrap();
            let _: i64 = pin
                .query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))
                .unwrap();
            std::cell::RefCell::new(Some(pin))
        };

        // Case A: First sidecar (-wal, index 0) succeeds moving to .stage_tmp, second (-shm, index 1) fails
        {
            let dir = make_isolated_dir("f1_partial_idx1");
            let db_dir = dir.join("live");
            let (db, wal_path) = setup_wal_only_track(&dir, &db_dir);
            let valid_v0 = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");
            let pin_cell = pin_wal_and_shm(&db.db_path);

            let res = restore_from_backup_with_hooks(
                &db,
                &valid_v0,
                &db_dir,
                RestoreHooks {
                    on_remove_sidecars: Some(&|_| {
                        drop(pin_cell.borrow_mut().take());
                        Ok(())
                    }),
                    on_stage_sidecar_index: Some(&|_, idx| {
                        if idx == 1 {
                            Err("Injected second sidecar stage failure".to_string())
                        } else {
                            Ok(())
                        }
                    }),
                    ..Default::default()
                },
            );
            let err = res.unwrap_err();
            assert!(err.contains("Injected second sidecar stage failure"));

            assert!(!sidecar_staged_path(&wal_path).exists());
            assert_live_db_has_exact_ids_and_is_writable(
                &db,
                &["t_base", "t_wal_only"],
                "t_w_f1b",
            );

            drop(db);
            fs::remove_dir_all(&dir).ok();
        }

        // Case B: All sidecars moved to .stage_tmp cleanly, then pre-replace `move_prev` fails (db_was_modified == false)
        {
            let dir = make_isolated_dir("f1_all_staged_then_move_prev");
            let db_dir = dir.join("live");
            let (db, wal_path) = setup_wal_only_track(&dir, &db_dir);
            let valid_v0 = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");
            let pin_cell = pin_wal_and_shm(&db.db_path);

            let res = restore_from_backup_with_hooks(
                &db,
                &valid_v0,
                &db_dir,
                RestoreHooks {
                    on_remove_sidecars: Some(&|_| {
                        drop(pin_cell.borrow_mut().take());
                        Ok(())
                    }),
                    on_replace_move_prev: Some(&|| {
                        Err("Injected move_prev failure after sidecar staging".to_string())
                    }),
                    ..Default::default()
                },
            );
            let err = res.unwrap_err();
            assert!(err.contains("Injected move_prev failure after sidecar staging"));
            assert!(!sidecar_staged_path(&wal_path).exists());
            assert_live_db_has_exact_ids_and_is_writable(
                &db,
                &["t_base", "t_wal_only"],
                "t_w_f1c",
            );

            drop(db);
            fs::remove_dir_all(&dir).ok();
        }
    }

    #[test]
    fn a1_f1_existing_unconfirmed_stage_file_is_never_overwritten() {
        let dir = make_isolated_dir("f1_no_overwrite_stage");
        let db_path = dir.join("music_studio.db");
        fs::write(&db_path, b"dummy").unwrap();
        let wal_path = sidecar_paths(&db_path)[0].clone();
        fs::write(&wal_path, b"real wal bytes").unwrap();
        let staged = sidecar_staged_path(&wal_path);
        fs::write(&staged, b"unconfirmed sentinel").unwrap();

        let err = match stage_sidecars_reversibly(&db_path, &RestoreHooks::default()) {
            Ok(_) => panic!("expected error when staged sidecar file already exists"),
            Err(e) => e,
        };
        assert!(err.message.contains("already exists"));
        assert!(err.moved.is_empty());
        assert_eq!(fs::read(&staged).unwrap(), b"unconfirmed sentinel");
        assert_eq!(fs::read(&wal_path).unwrap(), b"real wal bytes");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_f1_sidecar_rollback_failure_recovers_via_snapshot_or_disables_safely() {
        let pin_wal_and_shm = |db_path: &Path| {
            let pin =
                Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
            pin.execute("BEGIN DEFERRED", []).unwrap();
            let _: i64 = pin
                .query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))
                .unwrap();
            std::cell::RefCell::new(Some(pin))
        };

        // Part A: Partial sidecar moved, index 1 fails, and rolling back `.stage_tmp` fails -> falls back to snapshot
        {
            let dir = make_isolated_dir("f1_rb_fail_snapshot_ok");
            let db_dir = dir.join("live");
            let (db, _wal) = setup_wal_only_track(&dir, &db_dir);
            let valid_v0 = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");
            let pin_cell = pin_wal_and_shm(&db.db_path);

            let res = restore_from_backup_with_hooks(
                &db,
                &valid_v0,
                &db_dir,
                RestoreHooks {
                    on_remove_sidecars: Some(&|_| {
                        drop(pin_cell.borrow_mut().take());
                        Ok(())
                    }),
                    on_stage_sidecar_index: Some(&|_, idx| {
                        if idx == 1 {
                            Err("Injected stage idx 1 failure".to_string())
                        } else {
                            Ok(())
                        }
                    }),
                    on_restore_staged_sidecar: Some(&|_| {
                        Err("Injected sidecar rollback failure".to_string())
                    }),
                    ..Default::default()
                },
            );
            let err = res.unwrap_err();
            assert!(err.contains("Injected stage idx 1 failure"));
            assert!(err.contains("Injected sidecar rollback failure"));
            assert_live_db_has_exact_ids_and_is_writable(
                &db,
                &["t_base", "t_wal_only"],
                "t_w_f1d",
            );

            drop(db);
            fs::remove_dir_all(&dir).ok();
        }

        // Part B: Same partial + rollback fail, AND snapshot recovery sidecar cleanup also persistently locked -> disables cleanly
        {
            let dir = make_isolated_dir("f1_rb_fail_persistent_lock");
            let db_dir = dir.join("live");
            let (db, _wal) = setup_wal_only_track(&dir, &db_dir);
            let valid_v0 = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");
            let pin_cell = pin_wal_and_shm(&db.db_path);

            let res = restore_from_backup_with_hooks(
                &db,
                &valid_v0,
                &db_dir,
                RestoreHooks {
                    on_remove_sidecars: Some(&|_| {
                        drop(pin_cell.borrow_mut().take());
                        Ok(())
                    }),
                    on_stage_sidecar_index: Some(&|_, idx| {
                        if idx == 1 {
                            Err("Injected stage idx 1 failure".to_string())
                        } else {
                            Ok(())
                        }
                    }),
                    on_restore_staged_sidecar: Some(&|_| {
                        Err("Injected sidecar rollback failure".to_string())
                    }),
                    on_recovery_remove_sidecars: Some(&|_| {
                        Err("Persistent sidecar lock during snapshot recovery".to_string())
                    }),
                    ..Default::default()
                },
            );
            let err = res.unwrap_err();
            assert!(err.contains("CRITICAL"));
            assert!(err.contains("Persistent sidecar lock"));
            assert!(!db.is_connection_available());
            assert!(db_dir.join(PRE_RESTORE_BACKUP_FILENAME).exists());
            assert!(db.lock_conn().is_err());

            drop(db);
            fs::remove_dir_all(&dir).ok();
        }
    }

    // ── A1-F2 Isolated Per-Stage Fault Injection Tests ──────────────────────

    #[test]
    fn a1_10_fault_snapshot_creation_keeps_live_db_and_old_snapshot() {
        let dir = make_isolated_dir("10_snapshot");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_orig", "Orig", Some("A"), r"D:\T\o.flac"))
            .unwrap();
        let v0_backup = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");

        let err = restore_from_backup_with_hooks(
            &db,
            &v0_backup,
            &db_dir,
            RestoreHooks {
                on_snapshot: Some(&|| Err("Injected snapshot failure".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Injected snapshot failure"));
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_orig"], "t_w10");
        assert!(!db_dir.join(PRE_RESTORE_BACKUP_FILENAME).exists());

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_11_fault_close_connection_restores_live_handle_without_touching_db() {
        let dir = make_isolated_dir("11_close");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_orig", "Orig", Some("A"), r"D:\T\o.flac"))
            .unwrap();
        let v0_backup = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");

        let err = restore_from_backup_with_hooks(
            &db,
            &v0_backup,
            &db_dir,
            RestoreHooks {
                on_close_conn: Some(&|| Err("SQLITE_BUSY close failure".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("SQLITE_BUSY close failure"));
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_orig"], "t_w11");

        let snap = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        assert!(snap.exists());
        assert_eq!(read_track_ids_readonly(&snap), vec!["t_orig".to_string()]);

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_12_fault_sidecar_removal_recovers_live_db_cleanly() {
        let dir = make_isolated_dir("12_sidecar");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_orig", "Orig", Some("A"), r"D:\T\o.flac"))
            .unwrap();
        let v0_backup = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");

        let err = restore_from_backup_with_hooks(
            &db,
            &v0_backup,
            &db_dir,
            RestoreHooks {
                on_remove_sidecars: Some(&|_| Err("Injected sidecar unlink failure".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Injected sidecar unlink failure"));
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_orig"], "t_w12");

        let snap = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        assert!(snap.exists());
        assert_eq!(read_track_ids_readonly(&snap), vec!["t_orig".to_string()]);

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_13a_fault_replace_move_prev_recovers_from_snapshot() {
        let dir = make_isolated_dir("13a_move_prev");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_orig", "Orig", Some("A"), r"D:\T\o.flac"))
            .unwrap();
        let v0_backup = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");

        let err = restore_from_backup_with_hooks(
            &db,
            &v0_backup,
            &db_dir,
            RestoreHooks {
                on_replace_move_prev: Some(&|| Err("Injected move_prev failure".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Injected move_prev failure"));
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_orig"], "t_w13a");

        let snap = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        assert!(snap.exists());
        assert_eq!(read_track_ids_readonly(&snap), vec!["t_orig".to_string()]);

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_13b_fault_replace_move_new_recovers_from_snapshot() {
        let dir = make_isolated_dir("13b_move_new");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_orig", "Orig", Some("A"), r"D:\T\o.flac"))
            .unwrap();
        let v0_backup = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");

        let err = restore_from_backup_with_hooks(
            &db,
            &v0_backup,
            &db_dir,
            RestoreHooks {
                on_replace_move_new: Some(&|| Err("Injected move_new failure".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Injected move_new failure"));
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_orig"], "t_w13b");

        let snap = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        assert!(snap.exists());
        assert_eq!(read_track_ids_readonly(&snap), vec!["t_orig".to_string()]);

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_14_fault_reopen_db_recovers_from_snapshot() {
        let dir = make_isolated_dir("14_reopen");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_orig", "Orig", Some("A"), r"D:\T\o.flac"))
            .unwrap();
        let v0_backup = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");

        let err = restore_from_backup_with_hooks(
            &db,
            &v0_backup,
            &db_dir,
            RestoreHooks {
                on_reopen: Some(&|| Err("Injected reopen failure".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Injected reopen failure"));
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_orig"], "t_w14");

        let snap = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        assert!(snap.exists());
        assert_eq!(read_track_ids_readonly(&snap), vec!["t_orig".to_string()]);

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_15_fault_migration_rollback_recovers_from_snapshot() {
        let dir = make_isolated_dir("15_migration");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_orig", "Orig", Some("A"), r"D:\T\o.flac"))
            .unwrap();
        let v0_backup = build_valid_v0_backup_with_track(&dir, "v0.db", "t_bkp");

        let err = restore_from_backup_with_hooks(
            &db,
            &v0_backup,
            &db_dir,
            RestoreHooks {
                on_migration: Some(&|_| Err("Injected V1 migration failure".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Injected V1 migration failure"));
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_orig"], "t_w15");

        let snap = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        assert!(snap.exists());
        assert_eq!(read_track_ids_readonly(&snap), vec!["t_orig".to_string()]);

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    // ── A1-F3 Specific Snapshot Protection & Double-Failure Recovery Tests ──

    #[test]
    fn a1_f3_existing_pre_restore_replaced_cleanly_on_new_restore() {
        let dir = make_isolated_dir("f3_replace_old");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_v1", "V1", Some("A"), r"D:\T\1.flac"))
            .unwrap();

        let b_a = seed_backup_file(&dir, "ba.db", &[make_track("t_a", "A", None, r"D:\A.flac")]);
        let b_b = seed_backup_file(&dir, "bb.db", &[make_track("t_b", "B", None, r"D:\B.flac")]);

        restore_from_backup_with_hooks(&db, &b_a, &db_dir, RestoreHooks::default()).unwrap();
        let pre_restore = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        let old_tmp = db_dir.join("pre_restore_backup.db.old_tmp");
        assert_eq!(read_track_ids_readonly(&pre_restore), vec!["t_v1".to_string()]);
        assert!(!old_tmp.exists());

        restore_from_backup_with_hooks(&db, &b_b, &db_dir, RestoreHooks::default()).unwrap();
        assert_eq!(read_track_ids_readonly(&pre_restore), vec!["t_a".to_string()]);
        assert!(!old_tmp.exists());
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_b"], "t_w_f3a");

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_f3_promote_fails_old_snapshot_restored_intact() {
        let dir = make_isolated_dir("f3_promote_fail");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_live_1", "L1", None, r"D:\L1.flac"))
            .unwrap();

        let b_old = seed_backup_file(&dir, "b_old.db", &[make_track("t_old", "Old", None, r"D:\O.flac")]);
        restore_from_backup_with_hooks(&db, &b_old, &db_dir, RestoreHooks::default()).unwrap();

        let pre_restore = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        let old_tmp = db_dir.join("pre_restore_backup.db.old_tmp");
        assert_eq!(
            read_track_ids_readonly(&pre_restore),
            vec!["t_live_1".to_string()]
        );

        let b_next = seed_backup_file(&dir, "b_next.db", &[make_track("t_next", "Next", None, r"D:\N.flac")]);
        let err = restore_from_backup_with_hooks(
            &db,
            &b_next,
            &db_dir,
            RestoreHooks {
                on_promote_snapshot: Some(&|| Err("Injected snapshot promote failure".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Injected snapshot promote failure"));

        // Old snapshot must be restored cleanly to pre_restore_backup.db and live DB untouched
        assert!(pre_restore.exists());
        assert!(!old_tmp.exists());
        assert_eq!(
            read_track_ids_readonly(&pre_restore),
            vec!["t_live_1".to_string()]
        );
        assert_live_db_has_exact_ids_and_is_writable(&db, &["t_old"], "t_w_f3b");

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_f3_promote_and_old_restore_both_fail_preserves_old_tmp_and_next_restore_rescues_it() {
        let dir = make_isolated_dir("f3_double_fail");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_snap_old", "SnapOld", None, r"D:\SO.flac"))
            .unwrap();

        let b1 = seed_backup_file(&dir, "b1.db", &[make_track("t_live_cur", "LiveCur", None, r"D:\LC.flac")]);
        restore_from_backup_with_hooks(&db, &b1, &db_dir, RestoreHooks::default()).unwrap();

        let pre_restore = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        let old_tmp = db_dir.join("pre_restore_backup.db.old_tmp");
        assert_eq!(
            read_track_ids_readonly(&pre_restore),
            vec!["t_snap_old".to_string()]
        );

        let b2 = seed_backup_file(&dir, "b2.db", &[make_track("t_b2", "B2", None, r"D:\B2.flac")]);
        let err = restore_from_backup_with_hooks(
            &db,
            &b2,
            &db_dir,
            RestoreHooks {
                on_promote_snapshot: Some(&|| Err("Injected snapshot promote failure".to_string())),
                on_restore_old_snapshot: Some(&|| {
                    Err("Injected old snapshot restore failure".to_string())
                }),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Injected snapshot promote failure"));
        assert!(err.contains("Injected old snapshot restore failure"));

        // Crucial A1-F3 check: clean_transient_files MUST NOT delete old_tmp when pre_restore is missing!
        assert!(!pre_restore.exists());
        assert!(old_tmp.exists());
        assert!(validate_backup_source(&old_tmp).is_ok());
        assert_eq!(
            read_track_ids_readonly(&old_tmp),
            vec!["t_snap_old".to_string()]
        );

        // On next restore startup (`clean_transient_files` -> `reconcile_existing_snapshots`),
        // if that next restore fails before rotating, old_tmp was safely rescued back to pre_restore_backup.db!
        let err2 = restore_from_backup_with_hooks(
            &db,
            &b2,
            &db_dir,
            RestoreHooks {
                on_snapshot: Some(&|| Err("Abort after start".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err2.contains("Abort after start"));
        assert!(pre_restore.exists());
        assert!(!old_tmp.exists());
        assert_eq!(
            read_track_ids_readonly(&pre_restore),
            vec!["t_snap_old".to_string()]
        );

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a1_f3_valid_pre_restore_never_overwritten_by_stale_or_corrupt_old_tmp() {
        let dir = make_isolated_dir("f3_no_overwrite_valid");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();
        db.insert_or_update_track(&make_track("t_live", "Live", None, r"D:\L.flac"))
            .unwrap();

        let valid_pre = seed_backup_file(
            &dir,
            "seed_pre.db",
            &[make_track("t_good_snap", "GoodSnap", None, r"D:\GS.flac")],
        );
        let pre_restore = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        let old_tmp = db_dir.join("pre_restore_backup.db.old_tmp");
        fs::copy(&valid_pre, &pre_restore).unwrap();
        // Put stale / corrupt bytes into .old_tmp
        fs::write(&old_tmp, b"corrupt incomplete old snapshot").unwrap();

        let b_next = seed_backup_file(&dir, "b_next.db", &[make_track("t_next", "Next", None, r"D:\N.flac")]);
        let err = restore_from_backup_with_hooks(
            &db,
            &b_next,
            &db_dir,
            RestoreHooks {
                on_snapshot: Some(&|| Err("Stop before creating new snapshot".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Stop before creating new snapshot"));

        // Valid pre_restore_backup.db was NOT overwritten by corrupt .old_tmp, and stale .old_tmp was cleaned
        assert!(pre_restore.exists());
        assert!(!old_tmp.exists());
        assert_eq!(
            read_track_ids_readonly(&pre_restore),
            vec!["t_good_snap".to_string()]
        );

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }

    // ── Unrecoverable Double Fault Test ─────────────────────────────────────

    #[test]
    fn a1_16_recovery_failure_marks_connection_unavailable_and_blocks_operations() {
        let dir = make_isolated_dir("16_unavailable");
        let db_dir = dir.join("live");
        let db = Database::new(&db_dir).unwrap();

        db.insert_or_update_track(&make_track(
            "t_precious",
            "Precious Track",
            Some("Artist P"),
            r"D:\T\precious.flac",
        ))
        .unwrap();

        let other_backup = seed_backup_file(
            &dir,
            "other.db",
            &[make_track("t_other", "Other", Some("Artist O"), r"D:\O\1.flac")],
        );

        let err = restore_from_backup_with_hooks(
            &db,
            &other_backup,
            &db_dir,
            RestoreHooks {
                on_reopen: Some(&|| Err("Reopen failed intentionally".to_string())),
                on_recovery: Some(&|| Err("Disk failure during recovery".to_string())),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("CRITICAL"));
        assert!(err.contains("Reopen failed intentionally"));
        assert!(err.contains("Disk failure during recovery"));
        assert!(err.contains("unavailable"));

        assert!(!db.is_connection_available());

        let pre_restore_path = db_dir.join(PRE_RESTORE_BACKUP_FILENAME);
        assert!(pre_restore_path.exists());
        assert!(validate_backup_source(&pre_restore_path).is_ok());
        assert_eq!(
            read_track_ids_readonly(&pre_restore_path),
            vec!["t_precious".to_string()]
        );

        assert!(db.get_tracks(None, None, None, None, None, None, None, None, None, None).is_err());
        assert!(db.insert_or_update_track(&make_track("t_blocked", "Blocked", None, r"D:\B.flac")).is_err());
        assert!(db.update_track_metadata("t_precious", "X", None, None, "一般歌曲", "個人收藏", "個人使用", None, None, None, None, None, 0, None).is_err());
        assert!(db.get_stats().is_err());
        assert!(db.delete_track("t_precious").is_err());
        assert!(db.set_favorite("t_precious", true).is_err());
        assert!(db.get_albums_paged(None, None, None, 0, 50).is_err());
        assert!(db.get_album_detail("alb_any").is_err());
        assert!(db.get_artists_paged(None, None, None, 0, 50).is_err());
        assert!(db.get_artist_detail("art_unknown_artist").is_err());
        assert!(db.get_backup_records().is_err());
        assert!(db.lock_conn().is_err());
        assert!(restore_from_backup_with_hooks(&db, &other_backup, &db_dir, RestoreHooks::default()).is_err());

        drop(db);
        fs::remove_dir_all(&dir).ok();
    }
}
