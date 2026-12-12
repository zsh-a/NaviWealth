//! Connection-local sqlite-vec binding. Never load an external library or
//! register a process-wide hook on the ledger, backups or other databases.
use rusqlite::{Connection, Result, ffi};
use sqlite_vec as _; // Links the upstream amalgamation built with SQLITE_CORE.

// Upstream's Rust symbol is untyped (intended for sqlite3_auto_extension).
// Declare its actual signature from sqlite-vec.h for direct initialization.
unsafe extern "C" {
    fn sqlite3_vec_init(
        db: *mut ffi::sqlite3,
        error: *mut *mut std::ffi::c_char,
        api: *const ffi::sqlite3_api_routines,
    ) -> std::ffi::c_int;
}

pub fn open() -> Result<Connection> {
    let db = Connection::open_in_memory()?;
    let mut error = std::ptr::null_mut();
    // SAFETY: the fresh handle is live and exclusive throughout the call.
    // SQLITE_CORE does not read the API table. The error out-pointer is
    // writable and any message allocated by sqlite3_mprintf belongs to us.
    let rc = unsafe {
        let rc = sqlite3_vec_init(db.handle(), &mut error, std::ptr::null());
        ffi::sqlite3_free(error.cast());
        rc
    };
    if rc != ffi::SQLITE_OK {
        return Err(rusqlite::Error::SqliteFailure(ffi::Error::new(rc), None));
    }
    Ok(db)
}
