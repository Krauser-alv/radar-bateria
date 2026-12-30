use crate::battery::trends::{Analysis, Reading, MAX_GAP};
use crate::domain::{Device, KnownDevice, Level};
use crate::{domain::Settings, storage};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{c_char, c_int, c_void, CStr, CString},
    io::{BufWriter, Write},
    path::Path,
    ptr,
};

#[cfg_attr(windows, link(name = "winsqlite3", kind = "raw-dylib"))]
#[cfg_attr(target_os = "linux", link(name = "sqlite3"))]
extern "C" {
    fn sqlite3_open(filename: *const c_char, out: *mut *mut c_void) -> c_int;
    fn sqlite3_open_v2(
        filename: *const c_char,
        out: *mut *mut c_void,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut c_void) -> c_int;
    fn sqlite3_backup_init(
        dest: *mut c_void,
        dest_name: *const c_char,
        source: *mut c_void,
        source_name: *const c_char,
    ) -> *mut c_void;
    fn sqlite3_backup_step(backup: *mut c_void, pages: c_int) -> c_int;
    fn sqlite3_backup_finish(backup: *mut c_void) -> c_int;
    fn sqlite3_prepare_v2(
        db: *mut c_void,
        sql: *const c_char,
        count: c_int,
        statement: *mut *mut c_void,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(
        statement: *mut c_void,
        index: c_int,
        value: *const c_char,
        count: c_int,
        destructor: Option<unsafe extern "C" fn(*mut c_void)>,
    ) -> c_int;
    fn sqlite3_step(statement: *mut c_void) -> c_int;
    fn sqlite3_finalize(statement: *mut c_void) -> c_int;
    fn sqlite3_column_text(statement: *mut c_void, index: c_int) -> *const c_char;
    fn sqlite3_column_int64(statement: *mut c_void, index: c_int) -> i64;
    fn sqlite3_errmsg(db: *mut c_void) -> *const c_char;
    fn sqlite3_exec(
        db: *mut c_void,
        sql: *const c_char,
        callback: Option<
            unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int,
        >,
        ctx: *mut c_void,
        err: *mut *mut c_char,
    ) -> c_int;
}
struct Statement(*mut c_void);

impl Drop for Statement {
    fn drop(&mut self) {
        unsafe { sqlite3_finalize(self.0) };
    }
}

impl Statement {
    fn text(&self, index: c_int) -> &str {
        let ptr = unsafe { sqlite3_column_text(self.0, index) };
        if ptr.is_null() {
            ""
        } else {
            unsafe { CStr::from_ptr(ptr) }.to_str().unwrap_or_default()
        }
    }

    fn number(&self, index: c_int) -> i64 {
        unsafe { sqlite3_column_int64(self.0, index) }
    }
}

pub fn period_start(days: u16, now: u64) -> Result<u64, String> {
    match days {
        0 => Ok(0),
        7 | 30 | 90 | 180 | 365 | 730 => Ok(now.saturating_sub(u64::from(days) * 86400)),
        _ => Err(crate::i18n::tr("history.invalid_period").into()),
    }
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\0', "�").replace('\'', "''"))
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Point {
    pub device: String,
    pub name: String,
    pub source: String,
    pub session: i64,
    pub at: u64,
    pub until: u64,
    pub kind: String,
    pub level: u8,
    pub charging: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct Estimate {
    pub low_minutes: u64,
    pub high_minutes: u64,
    pub cycles: usize,
    pub target: String,
    pub median_error_minutes: Option<u64>,
    pub interval_coverage: Option<u8>,
    pub evaluated: usize,
}
#[derive(Serialize)]
pub struct HistoryView {
    pub points: Vec<Point>,
    pub devices: Vec<(String, String)>,
    pub estimate: Option<Estimate>,
    pub hours: f64,
    pub sessions: usize,
    pub total_points: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BatteryTime {
    pub low_minutes: u64,
    pub high_minutes: u64,
    pub target: String,
    pub recent: bool,
}

pub struct CardSeries {
    pub points: Vec<Point>,
    active_session: Option<i64>,
}

impl CardSeries {
    pub fn battery_time(&self, device: &Device) -> Option<BatteryTime> {
        if device.charging || !device.level.valid() {
            return None;
        }
        let last = self.points.last()?;
        let level = match device.level {
            Level::Percent(value) if last.kind == "percent" => value,
            Level::Tier(value) if last.kind == "tier" => value,
            _ => return None,
        };
        if last.charging
            || last.level != level
            || last.source != device.source
            || device.at.saturating_sub(last.until) > 65
        {
            return None;
        }
        if let Some(estimate) = (self.active_session == Some(last.session))
            .then(|| predict(&self.points))
            .flatten()
        {
            return Some(BatteryTime {
                low_minutes: estimate.low_minutes,
                high_minutes: estimate.high_minutes,
                target: estimate.target,
                recent: false,
            });
        }
        recent_battery_time(&self.points)
    }
}

struct Active {
    row: i64,
    session: i64,
    sample: Device,
    seen: u64,
    split_next: bool,
}
pub struct History {
    db: *mut c_void,
    active: BTreeMap<String, Active>,
    seq: i64,
    cleaned: u64,
    health_revision: u64,
    health_versions: BTreeMap<String, u64>,
    health_version_floor: u64,
    health_erase_epoch: u64,
}
// The desktop state owns the connection and serializes all access with a mutex.
unsafe impl Send for History {}
impl Drop for History {
    fn drop(&mut self) {
        unsafe { sqlite3_close(self.db) };
    }
}

impl History {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut history = Self::connect(path, false)?;
        history.query("PRAGMA busy_timeout=2000; PRAGMA trusted_schema=OFF;")?;
        history.migrate_schema(path)?;
        history.query("PRAGMA journal_mode=WAL")?;
        history.seq = history
            .query("SELECT MAX(COALESCE(MAX(id),0),COALESCE(MAX(session),0)) FROM readings")?
            .first()
            .and_then(|r| r[0].parse().ok())
            .unwrap_or(0);
        Ok(history)
    }

    const SCHEMA_VERSION: u32 = 2;

    fn version(&self) -> Result<u32, String> {
        self.query("PRAGMA user_version")?
            .first()
            .and_then(|row| row.first())
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| crate::i18n::tr("data.migration_error").into())
    }

    fn check_integrity(&self) -> Result<(), String> {
        if self.query("PRAGMA quick_check")? != [["ok".to_owned()]] {
            return Err(crate::i18n::tr("history.backup_invalid").into());
        }
        Ok(())
    }

    fn migrate_schema(&self, path: &Path) -> Result<(), String> {
        let version = self.version()?;
        if version > Self::SCHEMA_VERSION {
            return Err(crate::i18n::tr("data.future_schema").into());
        }
        if version == Self::SCHEMA_VERSION {
            return Ok(());
        }
        let existing = !self
            .query("SELECT 1 FROM sqlite_master WHERE type='table' LIMIT 1")?
            .is_empty();
        let backup_dir = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .filter(|_| path != Path::new(":memory:") && existing)
            .map(|dir| dir.join("backups"));
        let result = (|| {
            self.query("BEGIN IMMEDIATE")?;
            if self.version()? != version {
                return Err(crate::i18n::tr("data.migration_error").into());
            }
            if let Some(folder) = &backup_dir {
                // The writer lock prevents changes between the verified snapshot and migration.
                let source = Self::open_reader(path)?;
                source.check_integrity()?;
                std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
                let destination = crate::backup::unique_path(folder, "schema");
                source.copy_to(&destination, None)?;
                crate::data::mark_backup(folder.parent().unwrap_or(folder));
            }
            if version < 1 {
                self.query("CREATE TABLE IF NOT EXISTS readings(id INTEGER PRIMARY KEY, device TEXT NOT NULL, name TEXT NOT NULL, source TEXT NOT NULL,
                    session INTEGER NOT NULL, at INTEGER NOT NULL, until INTEGER NOT NULL, kind TEXT NOT NULL, level INTEGER NOT NULL, charging INTEGER NOT NULL);
                    CREATE INDEX IF NOT EXISTS readings_device_time ON readings(device, at);
                    CREATE INDEX IF NOT EXISTS readings_time ON readings(at);
                    PRAGMA user_version=1;")?;
            }
            if version < 2 {
                self.query("CREATE TABLE IF NOT EXISTS device_catalog (id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL);
                    CREATE TABLE IF NOT EXISTS preferences (id INTEGER PRIMARY KEY CHECK(id=1), json TEXT NOT NULL);
                    PRAGMA user_version=2;")?;
            }
            self.query("SELECT id,device,name,source,session,at,until,kind,level,charging FROM readings LIMIT 0;
                SELECT id,name,category FROM device_catalog LIMIT 0;
                SELECT id,json FROM preferences LIMIT 0;")?;
            self.query("COMMIT")?;
            Ok::<(), String>(())
        })();
        if let Some(folder) = backup_dir {
            crate::backup::prune_automatic(&folder, "schema-", 3);
        }
        if let Err(error) = result {
            let _ = self.query("ROLLBACK");
            return Err(format!(
                "{} ({error})",
                crate::i18n::tr("data.migration_error")
            ));
        }
        Ok(())
    }

    #[cfg(not(feature = "custom-protocol"))]
    pub fn seed_review(&mut self, at: u64, large: bool) -> Result<(), String> {
        if !self.query("SELECT 1 FROM readings LIMIT 1")?.is_empty() {
            return Ok(());
        }
        let cycles = if large { 6250 } else { 10 };
        let start = at.saturating_sub(cycles * 1200 + 600);
        self.query(&format!("BEGIN IMMEDIATE;
            WITH RECURSIVE sessions(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM sessions WHERE n<{cycles}),
            steps(s) AS (VALUES(0),(1),(2),(3)),
            devices(id,name,source,kind) AS (VALUES
                ('review:controller','Xbox Review Controller','xinput','tier'),
                ('review:headset','Review Headset','ble','percent'),
                ('review:mouse','Review Mouse','ble','percent'),
                ('review:keyboard','Review Keyboard','ble','percent'))
            INSERT INTO readings(device,name,source,session,at,until,kind,level,charging)
            SELECT id,name,source,n,{start}+n*1200+s*240,{start}+n*1200+(s+1)*240-30,kind,
                CASE WHEN kind='tier' THEN 3-s ELSE 81-s*7 END,0
            FROM sessions CROSS JOIN steps CROSS JOIN devices; COMMIT;"))?;
        self.seq = cycles as i64 * 16;
        Ok(())
    }

    pub fn open_reader(path: &Path) -> Result<Self, String> {
        let reader = Self::connect(path, true)?;
        reader.query("PRAGMA busy_timeout=25;")?;
        Ok(reader)
    }

    pub fn begin_read(&self) -> Result<(), String> {
        // SQLite starts its read snapshot at the first table access.
        self.query("BEGIN; SELECT at FROM readings LIMIT 1;")?;
        Ok(())
    }

    fn connect(path: &Path, read_only: bool) -> Result<Self, String> {
        let path = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        let mut db = ptr::null_mut();
        let code = unsafe {
            const SQLITE_OPEN_READONLY: c_int = 1;
            if read_only {
                sqlite3_open_v2(path.as_ptr(), &mut db, SQLITE_OPEN_READONLY, ptr::null())
            } else {
                sqlite3_open(path.as_ptr(), &mut db)
            }
        };
        let history = Self {
            db,
            active: BTreeMap::new(),
            seq: 0,
            cleaned: 0,
            health_revision: 0,
            health_versions: BTreeMap::new(),
            health_version_floor: 0,
            health_erase_epoch: 0,
        };
        if code != 0 {
            return Err(history.error());
        }
        Ok(history)
    }
    fn error(&self) -> String {
        if self.db.is_null() {
            return "SQLite no disponible".into();
        }
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.db)) }
            .to_string_lossy()
            .into_owned()
    }
    fn prepare(&self, sql: &CStr) -> Result<Statement, String> {
        let mut statement = ptr::null_mut();
        if unsafe { sqlite3_prepare_v2(self.db, sql.as_ptr(), -1, &mut statement, ptr::null_mut()) }
            != 0
        {
            return Err(self.error());
        }
        Ok(Statement(statement))
    }

    // A column view borrows Statement, so stepping needs an exclusive borrow.
    fn next_row(&self, statement: &mut Statement) -> Result<bool, String> {
        const SQLITE_ROW: c_int = 100;
        const SQLITE_DONE: c_int = 101;
        match unsafe { sqlite3_step(statement.0) } {
            SQLITE_ROW => Ok(true),
            SQLITE_DONE => Ok(false),
            _ => Err(self.error()),
        }
    }

    fn query(&self, sql: &str) -> Result<Vec<Vec<String>>, String> {
        unsafe extern "C" fn collect(
            ctx: *mut c_void,
            n: c_int,
            values: *mut *mut c_char,
            _: *mut *mut c_char,
        ) -> c_int {
            let rows = &mut *ctx.cast::<Vec<Vec<String>>>();
            rows.push(
                std::slice::from_raw_parts(values, n as usize)
                    .iter()
                    .map(|&p| {
                        if p.is_null() {
                            String::new()
                        } else {
                            CStr::from_ptr(p).to_string_lossy().into_owned()
                        }
                    })
                    .collect(),
            );
            0
        }
        let sql = CString::new(sql).map_err(|e| e.to_string())?;
        let mut rows: Vec<Vec<String>> = Vec::new();
        let code = unsafe {
            sqlite3_exec(
                self.db,
                sql.as_ptr(),
                Some(collect),
                (&mut rows as *mut Vec<Vec<String>>).cast(),
                ptr::null_mut(),
            )
        };
        if code == 0 {
            Ok(rows)
        } else {
            Err(self.error())
        }
    }

    pub fn backup_to(&self, path: &Path, settings: &Settings) -> Result<(), String> {
        self.copy_to(path, Some(settings))
    }

    pub fn copy_to(&self, path: &Path, settings: Option<&Settings>) -> Result<(), String> {
        // Reserve a unique file; the SQLite backup API includes committed WAL data.
        std::fs::File::create_new(path).map_err(|error| error.to_string())?;
        let result: Result<(), String> = (|| {
            let destination = Self::connect(path, false)?;
            let main = c"main";
            let backup = unsafe {
                sqlite3_backup_init(destination.db, main.as_ptr(), self.db, main.as_ptr())
            };
            if backup.is_null() {
                return Err(destination.error());
            }
            let step = unsafe { sqlite3_backup_step(backup, -1) };
            let finish = unsafe { sqlite3_backup_finish(backup) };
            if step != 101 || finish != 0 {
                return Err(destination.error());
            }
            if let Some(settings) = settings {
                destination.save_preferences(settings)?;
            }
            destination.check_integrity()?;
            destination.query("PRAGMA journal_mode=DELETE")?;
            drop(destination);
            std::fs::OpenOptions::new()
                .write(true)
                .open(path)
                .and_then(|file| file.sync_all())
                .map_err(|error| error.to_string())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(path);
        }
        result
    }

    pub fn validate_backup(path: &Path) -> Result<(), String> {
        let invalid = || crate::i18n::tr("history.backup_invalid").to_string();
        if !path.is_file() {
            return Err(invalid());
        }
        let db = Self::open_reader(path).map_err(|_| invalid())?;
        db.query("PRAGMA trusted_schema=OFF")
            .map_err(|_| invalid())?;
        if db.version().map_err(|_| invalid())? > Self::SCHEMA_VERSION {
            return Err(crate::i18n::tr("data.future_schema").into());
        }
        if db.query("PRAGMA quick_check").map_err(|_| invalid())? != vec![vec!["ok".to_string()]] {
            return Err(invalid());
        }
        let tables = db.query("SELECT name FROM sqlite_master WHERE type='table' AND name IN ('readings','device_catalog') ORDER BY name").map_err(|_| invalid())?;
        if tables
            != vec![
                vec!["device_catalog".to_string()],
                vec!["readings".to_string()],
            ]
        {
            return Err(invalid());
        }
        db.query(
            "SELECT device,name,source,session,at,until,kind,level,charging FROM readings LIMIT 0",
        )
        .map_err(|_| invalid())?;
        db.query("SELECT id,name,category FROM device_catalog LIMIT 0")
            .map_err(|_| invalid())?;
        Ok(())
    }

    #[cfg(test)]
    pub fn restore_readings(&mut self, path: &Path) -> Result<(), String> {
        self.restore(path, None).map(|_| ())
    }

    pub fn restore(
        &mut self,
        path: &Path,
        settings: Option<&Settings>,
    ) -> Result<Vec<KnownDevice>, String> {
        Self::validate_backup(path)?;
        let source = path
            .to_str()
            .ok_or_else(|| crate::i18n::tr("history.backup_invalid").to_string())?;
        self.query("PRAGMA trusted_schema=OFF")?;
        self.query(&format!(
            "ATTACH DATABASE {} AS radar_backup",
            quote(source)
        ))?;
        let result: Result<(Vec<KnownDevice>, i64), String> = (|| {
            self.query("BEGIN IMMEDIATE")?;
            let invalid = self.query("SELECT 1 FROM radar_backup.readings WHERE typeof(device)!='text' OR length(device)>256 OR typeof(name)!='text' OR length(name)>256 OR typeof(source)!='text' OR length(source)>64 OR typeof(session)!='integer' OR session<1 OR session>9007199254740991 OR typeof(at)!='integer' OR at<0 OR typeof(until)!='integer' OR until<at OR kind NOT IN ('tier','percent') OR typeof(level)!='integer' OR level<0 OR (kind='tier' AND level>3) OR level>100 OR charging NOT IN (0,1) LIMIT 1")?;
            if !invalid.is_empty() {
                return Err(crate::i18n::tr("history.backup_invalid").into());
            }
            if settings.is_some() {
                self.query("DELETE FROM device_catalog")?;
            }
            self.query("DELETE FROM readings; INSERT INTO readings(device,name,source,session,at,until,kind,level,charging) SELECT device,name,source,session,at,until,kind,level,charging FROM radar_backup.readings ORDER BY at, id;
                INSERT OR IGNORE INTO device_catalog(id,name,category) SELECT id,name,category FROM radar_backup.device_catalog WHERE typeof(id)='text' AND length(id)<=256 AND typeof(name)='text' AND length(name)<=256 AND category IN ('controller','mouse','keyboard','headset','other','internal');")?;
            if let Some(settings) = settings {
                self.save_preferences(settings)?;
            }
            let known = self.known_devices()?;
            let seq = self
                .query("SELECT MAX(COALESCE(MAX(id),0),COALESCE(MAX(session),0)) FROM readings")?
                .first()
                .and_then(|r| r.first())
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            self.query("COMMIT")?;
            Ok((known, seq))
        })();
        if result.is_err() {
            let _ = self.query("ROLLBACK");
        }
        let detached = self.query("DETACH DATABASE radar_backup");
        let (known, seq) = result?;
        if let Err(error) = detached {
            eprintln!("{error}");
        }
        self.active.clear();
        self.seq = seq;
        self.health_revision += 1;
        self.health_versions.clear();
        self.health_version_floor = self.health_revision;
        self.health_erase_epoch = self.health_revision;
        Ok(known)
    }

    pub fn load_preferences(&self) -> Result<Option<Settings>, String> {
        self.query("SELECT json FROM preferences WHERE id=1")?
            .first()
            .map(|row| storage::parse(row[0].as_bytes()))
            .transpose()
    }

    pub fn save_preferences(&self, settings: &Settings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        storage::parse(json.as_bytes())?;
        self.query(&format!(
            "INSERT OR REPLACE INTO preferences VALUES (1,{})",
            quote(&json)
        ))?;
        Ok(())
    }

    pub fn retention_impact(&self, cutoff: u64) -> Result<crate::data::Impact, String> {
        let rows = self.query(&format!(
            "SELECT COUNT(*), COUNT(DISTINCT device) FROM readings WHERE until < {cutoff}"
        ))?;
        Self::impact(rows)
    }

    pub fn storage_counts(&self) -> Result<crate::data::Impact, String> {
        Self::impact(self.query("SELECT (SELECT COUNT(*) FROM readings), (SELECT COUNT(*) FROM (SELECT id FROM device_catalog UNION SELECT device FROM readings))")?)
    }

    fn impact(rows: Vec<Vec<String>>) -> Result<crate::data::Impact, String> {
        let row = rows
            .first()
            .ok_or(crate::i18n::tr("native.history_unavailable"))?;
        Ok(crate::data::Impact {
            readings: row
                .first()
                .and_then(|v| v.parse().ok())
                .ok_or(crate::i18n::tr("native.history_unavailable"))?,
            devices: row
                .get(1)
                .and_then(|v| v.parse().ok())
                .ok_or(crate::i18n::tr("native.history_unavailable"))?,
        })
    }

    pub fn record(&mut self, devices: &[Device], now: u64, retention: u16) -> Result<(), String> {
        if retention != 0 && now.saturating_sub(self.cleaned) >= 3600 {
            self.query(&format!(
                "DELETE FROM readings WHERE until < {}",
                now.saturating_sub(u64::from(retention) * 86400)
            ))?;
            self.cleaned = now;
        }
        let present: BTreeSet<_> = devices
            .iter()
            .filter(|d| d.level.valid() && !matches!(d.source.as_str(), "demo" | "manual"))
            .map(|d| d.id.as_str())
            .collect();
        self.active.retain(|id, _| present.contains(id.as_str()));
        for d in devices.iter().filter(|d| {
            !matches!(d.source.as_str(), "demo" | "manual") && present.contains(d.id.as_str())
        }) {
            let previous = self.active.get(&d.id);
            if previous.is_some_and(|a| a.sample.at >= d.at) {
                continue;
            }
            let (kind, level) = match d.level {
                Level::Tier(n) => ("tier", n),
                Level::Percent(n) => ("percent", n),
                _ => continue,
            };
            let continuous = previous.filter(|a| {
                !a.split_next
                    && d.at.saturating_sub(a.seen) <= MAX_GAP
                    && std::mem::discriminant(&d.level) == std::mem::discriminant(&a.sample.level)
                    && d.source == a.sample.source
                    && d.charging == a.sample.charging
                    && d.level.score() <= a.sample.level.score()
            });
            if let Some(a) = continuous.filter(|a| a.sample.level == d.level) {
                if d.source == "internal" {
                    // System battery history records changes. OS estimates provide internal
                    // runtime, so periodic confirmation of the same percent needs no SQL write.
                    let a = self.active.get_mut(&d.id).unwrap();
                    a.seen = d.at;
                    a.sample.at = d.at;
                    continue;
                }
                self.query(&format!(
                    "UPDATE readings SET until={} WHERE id={}",
                    d.at, a.row
                ))?;
                if let Some(a) = self.active.get_mut(&d.id) {
                    a.seen = d.at;
                    a.sample.at = d.at;
                }
                continue;
            }
            self.seq += 1;
            let session = continuous.map_or(self.seq, |a| a.session);
            self.query(&format!(
                "INSERT INTO readings VALUES({},{},{},{},{},{},{},{},{},{})",
                self.seq,
                quote(&d.id),
                quote(&d.name),
                quote(&d.source),
                session,
                d.at,
                d.at,
                quote(kind),
                level,
                u8::from(d.charging)
            ))?;
            self.mark_health_change(&d.id);
            self.active.insert(
                d.id.clone(),
                Active {
                    row: self.seq,
                    session,
                    sample: d.clone(),
                    seen: d.at,
                    split_next: false,
                },
            );
        }
        Ok(())
    }
    pub fn split_next(&mut self, id: &str) {
        if let Some(active) = self.active.get_mut(id) {
            active.split_next = true;
        }
    }
    pub fn reset_sessions(&mut self) {
        self.active.clear();
    }
    pub fn clear(&mut self, id: Option<&str>) -> Result<(), String> {
        match id {
            Some(id) => {
                self.query(&format!("DELETE FROM readings WHERE device={}", quote(id)))?;
                self.active.remove(id);
            }
            None => {
                self.query("DELETE FROM readings")?;
                self.reset_sessions();
            }
        }
        if let Some(id) = id {
            self.mark_health_change(id);
        } else {
            self.health_revision += 1;
            self.health_versions.clear();
            self.health_version_floor = self.health_revision;
        }
        self.health_erase_epoch = self.health_revision;
        Ok(())
    }

    fn mark_health_change(&mut self, id: &str) {
        self.health_revision += 1;
        if let Some(version) = self.health_versions.get_mut(id) {
            *version = self.health_revision;
            return;
        }
        // Settings limit the simultaneous tracked devices to 256. Discard older
        // revision keys on churn, invalidating their cached entries via the floor.
        if self.health_versions.len() == 256 {
            self.health_versions.clear();
            self.health_version_floor = self.health_revision;
        }
        self.health_versions
            .insert(id.to_owned(), self.health_revision);
    }

    pub fn health_device_revision(&self, id: &str) -> u64 {
        self.health_versions
            .get(id)
            .copied()
            .unwrap_or(self.health_version_floor)
    }

    pub fn health_revision(&self) -> u64 {
        self.health_revision
    }

    pub fn health_erase_epoch(&self) -> u64 {
        self.health_erase_epoch
    }

    pub fn health_analyses(
        &self,
        devices: &BTreeMap<String, u64>,
        since: u64,
        now: u64,
    ) -> Result<BTreeMap<String, Analysis>, String> {
        let mut analyses: BTreeMap<String, Analysis> = devices
            .keys()
            .map(|id| (id.clone(), Analysis::default()))
            .collect();
        if devices.is_empty() {
            return Ok(analyses);
        }
        // Reuse the per-device time index and stream the snapshot without retaining readings.
        let placeholders = vec!["?"; devices.len()].join(",");
        let sql = CString::new(format!(
            "SELECT device,source,kind,session,at,until,level,charging FROM readings
             WHERE device IN ({placeholders}) AND at >= {since} AND at <= {now}
             ORDER BY device,at,id"
        ))
        .map_err(|error| error.to_string())?;
        let mut statement = self.prepare(&sql)?;
        for (index, id) in devices.keys().enumerate() {
            // SQLITE_STATIC is safe because devices outlives the statement and each key is immutable.
            if unsafe {
                sqlite3_bind_text(
                    statement.0,
                    (index + 1) as c_int,
                    id.as_ptr().cast(),
                    id.len() as c_int,
                    None,
                )
            } != 0
            {
                return Err(self.error());
            }
        }
        while self.next_row(&mut statement)? {
            let id = statement.text(0);
            let Some(analysis) = analyses.get_mut(id) else {
                continue;
            };
            let (Ok(at), Ok(until), Ok(level)) = (
                u64::try_from(statement.number(4)),
                u64::try_from(statement.number(5)),
                u8::try_from(statement.number(6)),
            ) else {
                continue;
            };
            let charging = statement.number(7);
            if !(0..=1).contains(&charging) {
                continue;
            }
            analysis.read(
                Reading {
                    source: statement.text(1),
                    kind: statement.text(2),
                    session: statement.number(3),
                    at,
                    until,
                    level,
                    charging: charging == 1,
                },
                since.max(devices[id]),
                now,
            );
        }
        Ok(analyses)
    }

    pub fn latest_devices(&self) -> Result<Vec<(String, String, u64)>, String> {
        Ok(self
            .query("SELECT device,name,MAX(until) FROM readings GROUP BY device")?
            .into_iter()
            .filter_map(|row| Some((row[0].clone(), row[1].clone(), row[2].parse().ok()?)))
            .collect())
    }

    pub fn known_devices(&self) -> Result<Vec<KnownDevice>, String> {
        Ok(self
            .query("SELECT id,name,category FROM device_catalog")?
            .into_iter()
            .filter_map(|row| {
                let [id, name, category] = <[String; 3]>::try_from(row).ok()?;
                Some(KnownDevice { id, name, category })
            })
            .collect())
    }

    pub fn remember_device(&self, device: &KnownDevice) -> Result<(), String> {
        self.query(&format!(
            "INSERT INTO device_catalog (id,name,category) VALUES ({},{},{}) \
             ON CONFLICT(id) DO UPDATE SET name=excluded.name,category=excluded.category",
            quote(&device.id),
            quote(&device.name),
            quote(&device.category)
        ))
        .map(|_| ())
    }

    // Keep only the final Point values, never the full SQLite result as strings.
    fn read_points(
        &self,
        filter: &str,
        limit: Option<usize>,
        mut emit: impl FnMut(Point),
    ) -> Result<(), String> {
        let order = match limit {
            Some(limit) => format!("at DESC,id DESC LIMIT {limit}"),
            None => "at,id".to_owned(),
        };
        let sql = CString::new(format!(
            "SELECT device,name,source,session,at,until,kind,level,charging
             FROM readings WHERE {filter} ORDER BY {order}"
        ))
        .map_err(|err| err.to_string())?;
        let mut statement = self.prepare(&sql)?;
        while self.next_row(&mut statement)? {
            if let Some(point) = Self::point(|column| statement.text(column)) {
                emit(point);
            }
        }
        Ok(())
    }

    fn point<'a>(column: impl Fn(c_int) -> &'a str) -> Option<Point> {
        Some(Point {
            session: column(3).parse().ok()?,
            at: column(4).parse().ok()?,
            until: column(5).parse().ok()?,
            level: column(7).parse().ok()?,
            charging: column(8) == "1",
            device: column(0).to_owned(),
            name: column(1).to_owned(),
            source: column(2).to_owned(),
            kind: column(6).to_owned(),
        })
    }

    pub fn active_card_series(&self, devices: &[Device]) -> BTreeMap<String, CardSeries> {
        devices
            .iter()
            .map(|device| {
                let active_session = self
                    .active
                    .get(&device.id)
                    .filter(|active| !active.split_next)
                    .map(|active| active.session);
                (
                    device.id.clone(),
                    CardSeries {
                        points: Vec::new(),
                        active_session,
                    },
                )
            })
            .collect()
    }

    pub fn read_card_series(
        &self,
        series: &mut BTreeMap<String, CardSeries>,
        since: u64,
    ) -> Result<(), String> {
        if series.is_empty() {
            return Ok(());
        }
        let ids = series
            .keys()
            .map(|id| quote(id))
            .collect::<Vec<_>>()
            .join(",");
        let filter = format!("until>={since} AND device IN ({ids})");
        self.read_points(&filter, None, |point| {
            if let Some(device) = series.get_mut(&point.device) {
                device.points.push(point);
            }
        })
    }

    pub fn active_history_session(&self, device: Option<&str>) -> Option<i64> {
        self.active
            .get(device?)
            .filter(|active| !active.split_next)
            .map(|active| active.session)
    }

    #[cfg(test)]
    pub fn view(&self, device: Option<&str>, since: u64) -> Result<HistoryView, String> {
        self.panel_view(device, since, self.active_history_session(device))
    }

    fn history_filter(device: Option<&str>, since: u64) -> String {
        let filter = device
            .map(|id| format!(" AND device={}", quote(id)))
            .unwrap_or_default();
        format!("until>={since}{filter}")
    }

    pub fn panel_view(
        &self,
        device: Option<&str>,
        since: u64,
        active: Option<i64>,
    ) -> Result<HistoryView, String> {
        let devices = self
            .query("SELECT device,MAX(name) FROM readings GROUP BY device ORDER BY MAX(name)")?
            .into_iter()
            .map(|r| (r[0].clone(), r[1].clone()))
            .collect();
        let filter = Self::history_filter(device, since);
        let totals = self.query(&format!(
            "SELECT COUNT(*), COUNT(DISTINCT session),
             TOTAL(CASE WHEN charging=0 THEN MAX(0,until-MAX(at,{since})) ELSE 0 END)
             FROM readings WHERE {filter}"
        ))?;
        let totals = &totals[0];
        let total_points = totals[0].parse().unwrap_or_default();
        let sessions = totals[1].parse().unwrap_or_default();
        let hours = totals[2].parse::<f64>().unwrap_or_default() / 3600.0;
        let limit = if device.is_some() { 1200 } else { 15 };
        let mut points = Vec::new();
        self.read_points(&filter, Some(limit), |point| points.push(point))?;
        points.reverse();
        let estimate =
            if active.is_some() && points.last().is_some_and(|p| Some(p.session) == active) {
                if total_points > points.len() {
                    let mut full = Vec::new();
                    self.read_points(&filter, None, |point| full.push(point))?;
                    predict(&full)
                } else {
                    predict(&points)
                }
            } else {
                None
            };
        Ok(HistoryView {
            points,
            devices,
            estimate,
            hours,
            sessions,
            total_points,
        })
    }

    pub fn export_csv(&self, device: Option<&str>, since: u64, path: &Path) -> Result<(), String> {
        let parent = path
            .parent()
            .ok_or(crate::i18n::tr("history.backup_invalid"))?;
        let temporary = crate::backup::unique_path(parent, ".radar-csv").with_extension("tmp");
        let file = std::fs::File::create_new(&temporary).map_err(csv_error)?;
        let result = self
            .write_csv(device, since, file)
            .and_then(|_| crate::native::move_file(&temporary, path).map_err(csv_error));
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result
    }

    fn write_csv(
        &self,
        device: Option<&str>,
        since: u64,
        file: std::fs::File,
    ) -> Result<(), String> {
        let filter = Self::history_filter(device, since);
        let sql = CString::new(format!(
            "SELECT device,name,source,session,strftime('%Y-%m-%dT%H:%M:%fZ',at,'unixepoch'),
             strftime('%Y-%m-%dT%H:%M:%fZ',until,'unixepoch'),kind,level,
             CASE WHEN charging=1 THEN 'sí' ELSE 'no' END FROM readings
             WHERE {filter} ORDER BY at,id"
        ))
        .map_err(csv_error)?;
        let mut statement = self.prepare(&sql)?;
        let mut output = BufWriter::new(file);
        write!(
            output,
            "\u{feff}Dispositivo,Nombre,Fuente,Sesión,Inicio UTC,Fin UTC,Tipo,Nivel,Cargando"
        )
        .map_err(csv_error)?;
        while self.next_row(&mut statement)? {
            output.write_all(b"\r\n").map_err(csv_error)?;
            for index in 0..9 {
                if index != 0 {
                    output.write_all(b",").map_err(csv_error)?;
                }
                csv_cell(&mut output, statement.text(index)).map_err(csv_error)?;
            }
        }
        output.flush().map_err(csv_error)?;
        output.get_ref().sync_all().map_err(csv_error)
    }
}

fn csv_error(error: impl std::fmt::Display) -> String {
    format!(
        "{} ({error})",
        crate::i18n::text("No se pudo guardar el CSV.", "The CSV could not be saved.")
    )
}

fn csv_cell(output: &mut impl Write, value: &str) -> std::io::Result<()> {
    output.write_all(b"\"")?;
    if value.starts_with(['\t', '\r', '\n', ' ', '=', '+', '-', '@']) {
        output.write_all(b"'")?;
    }
    let mut fragments = value.split('"');
    output.write_all(fragments.next().unwrap_or_default().as_bytes())?;
    for fragment in fragments {
        output.write_all(b"\"\"")?;
        output.write_all(fragment.as_bytes())?;
    }
    output.write_all(b"\"")
}

fn quantile(data: &[f64], q: f64) -> f64 {
    let mut sorted = data.to_vec();
    sorted.sort_by(f64::total_cmp);
    let index = (sorted.len() - 1) as f64 * q;
    let low = index.floor() as usize;
    let high = index.ceil() as usize;
    sorted[low] + (sorted[high] - sorted[low]) * (index - low as f64)
}

// A Fenwick tree counts each rate in the chronological training prefix.
struct TrainingQuantiles {
    values: Vec<f64>,
    counts: Vec<usize>,
}

impl TrainingQuantiles {
    fn new(data: &[f64]) -> Self {
        let mut values = data.to_vec();
        values.sort_by(f64::total_cmp);
        values.dedup();
        let counts = vec![0; values.len() + 1];
        Self { values, counts }
    }

    fn insert(&mut self, value: f64) {
        let mut index = self
            .values
            .binary_search_by(|v| v.total_cmp(&value))
            .unwrap()
            + 1;
        while index < self.counts.len() {
            self.counts[index] += 1;
            index += index & index.wrapping_neg();
        }
    }

    fn select(&self, mut rank: usize) -> f64 {
        let mut index = 0;
        let mut step = 1 << self.values.len().ilog2();
        while step != 0 {
            let next = index + step;
            if next < self.counts.len() && self.counts[next] <= rank {
                rank -= self.counts[next];
                index = next;
            }
            step >>= 1;
        }
        self.values[index]
    }

    fn quantile(&self, count: usize, q: f64) -> f64 {
        let index = (count - 1) as f64 * q;
        let low = index.floor() as usize;
        let lower = self.select(low);
        let upper = self.select(index.ceil() as usize);
        lower + (upper - lower) * (index - low as f64)
    }
}

fn recent_battery_time(points: &[Point]) -> Option<BatteryTime> {
    let last = points.last()?;
    let target = 10;
    if last.kind != "percent" || last.level <= target || last.charging {
        return None;
    }
    let mut rates = Vec::new();
    let mut seconds = 0;
    let mut points_lost = 0;
    for pair in points.windows(2).rev().take(8) {
        let [earlier, later] = [&pair[0], &pair[1]];
        if earlier.session != last.session
            || earlier.kind != last.kind
            || earlier.source != last.source
            || earlier.charging
            || later.at.saturating_sub(earlier.until) > 65
        {
            break;
        }
        let drop = earlier.level.checked_sub(later.level)?;
        let duration = later.at.saturating_sub(earlier.at);
        if !(1..=12).contains(&drop) || duration < 90 {
            break;
        }
        rates.push(duration as f64 / f64::from(drop));
        seconds += duration;
        points_lost += u64::from(drop);
    }
    if rates.len() < 2 || points_lost < 3 || seconds < 600 {
        return None;
    }
    let low = quantile(&rates, 0.1);
    let high = quantile(&rates, 0.9);
    if high / low > 3.0 {
        return None;
    }
    let remaining = f64::from(last.level - target) / 60.0;
    Some(BatteryTime {
        low_minutes: (low * remaining).floor() as u64,
        high_minutes: (high * remaining).ceil() as u64,
        target: "10 %".into(),
        recent: true,
    })
}

fn predict(points: &[Point]) -> Option<Estimate> {
    let last = points.last()?;
    let tier = last.kind == "tier";
    let target = if tier { 0 } else { 10 };
    if last.charging || last.level <= target {
        return None;
    }
    let mut sessions: BTreeMap<i64, Vec<&Point>> = BTreeMap::new();
    for p in points.iter().filter(|p| {
        !p.charging && p.session != last.session && p.kind == last.kind && p.source == last.source
    }) {
        sessions.entry(p.session).or_default().push(p);
    }
    let mut data = Vec::new();
    let elapsed = if tier {
        points
            .iter()
            .find(|p| p.session == last.session && p.level == last.level)
            .filter(|p| points.iter().any(|q| q.session == p.session && q.at < p.at))
            .map_or(0, |p| last.until.saturating_sub(p.at)) as f64
    } else {
        0.0
    };
    for cycle in sessions.values() {
        let end = cycle.last()?;
        if end.level > target {
            continue;
        }
        if tier {
            let Some((index, start)) = cycle
                .iter()
                .enumerate()
                .find(|(_, p)| p.level == last.level)
            else {
                continue;
            };
            if index == 0 || end.at.saturating_sub(start.at) < 60 {
                continue;
            }
            if cycle[index..]
                .windows(2)
                .any(|p| p[0].level != p[1].level + 1 || p[1].at.saturating_sub(p[0].until) > 65)
            {
                continue;
            }
            data.push(end.at.saturating_sub(start.at) as f64);
        } else {
            let Some(start) = cycle.first() else {
                continue;
            };
            if start.level < 70 || cycle.len() < 4 || end.at.saturating_sub(start.at) < 1800 {
                continue;
            }
            let rates: Vec<_> = cycle
                .windows(2)
                .filter_map(|p| {
                    let drop = p[0].level.checked_sub(p[1].level)?;
                    let time = p[1].at.saturating_sub(p[0].at);
                    (drop > 0
                        && drop <= 12
                        && time >= 90
                        && p[1].at.saturating_sub(p[0].until) <= 65)
                        .then(|| time as f64 / f64::from(drop))
                })
                .collect();
            if rates.len() < 3 {
                continue;
            }
            data.push(quantile(&rates, 0.5) * f64::from(last.level - target));
        }
    }
    if data.len() < 3 {
        return None;
    }
    let low = quantile(&data, 0.1);
    let high = quantile(&data, 0.9);
    if low <= elapsed || high / low > 3.0 {
        return None;
    }
    let mut errors = Vec::new();
    let mut hits = 0;
    let mut training = TrainingQuantiles::new(&data);
    for (i, &actual) in data.iter().enumerate() {
        if i >= 3 {
            errors.push((training.quantile(i, 0.5) - actual).abs());
            if (training.quantile(i, 0.1)..=training.quantile(i, 0.9)).contains(&actual) {
                hits += 1;
            }
        }
        training.insert(actual);
    }
    Some(Estimate {
        low_minutes: ((low - elapsed) / 60.0).floor() as u64,
        high_minutes: ((high - elapsed) / 60.0).ceil() as u64,
        cycles: data.len(),
        target: if tier { "Crítica" } else { "10 %" }.into(),
        median_error_minutes: (!errors.is_empty())
            .then(|| (quantile(&errors, 0.5) / 60.0).round() as u64),
        interval_coverage: (!errors.is_empty()).then(|| (hits * 100 / errors.len()) as u8),
        evaluated: errors.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_dir() -> std::path::PathBuf {
        let path = crate::backup::unique_path(&std::env::temp_dir(), "radar-db-fixture");
        std::fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn migration_preserves_original_snapshot_and_rejects_future_versions() {
        let dir = fixture_dir();
        let path = dir.join("history.sqlite3");
        {
            let old = History::connect(&path, false).unwrap();
            old.query("CREATE TABLE readings(id INTEGER PRIMARY KEY,device TEXT,name TEXT,source TEXT,session INTEGER,at INTEGER,until INTEGER,kind TEXT,level INTEGER,charging INTEGER);
                INSERT INTO readings VALUES(1,'dev','Saved','ble',1,100,120,'percent',75,0);").unwrap();
        }
        {
            let migrated = History::open(&path).unwrap();
            assert_eq!(migrated.version().unwrap(), History::SCHEMA_VERSION);
            assert_eq!(migrated.view(None, 0).unwrap().points.len(), 1);
            let backup = std::fs::read_dir(dir.join("backups"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            let original = History::open_reader(&backup).unwrap();
            assert_eq!(original.version().unwrap(), 0);
            original.check_integrity().unwrap();
            assert_eq!(
                original.query("SELECT level FROM readings").unwrap(),
                [["75"]]
            );
            migrated.query("PRAGMA user_version=99").unwrap();
        }
        assert!(History::open(&path).is_err());
        let later = History::open_reader(&path).unwrap();
        assert_eq!(later.version().unwrap(), 99);
        assert_eq!(later.query("SELECT level FROM readings").unwrap(), [["75"]]);
        drop(later);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn interrupted_migration_rolls_back_ddl_and_keeps_the_verified_backup() {
        let dir = fixture_dir();
        let path = dir.join("history.sqlite3");
        {
            let old = History::connect(&path, false).unwrap();
            old.query("CREATE TABLE device_catalog (invalid_column TEXT); INSERT INTO device_catalog VALUES('keep');").unwrap();
        }
        assert!(History::open(&path).is_err());
        let original = History::open_reader(&path).unwrap();
        assert_eq!(original.version().unwrap(), 0);
        assert_eq!(
            original
                .query("SELECT invalid_column FROM device_catalog")
                .unwrap(),
            [["keep"]]
        );
        assert!(original.query("SELECT id FROM readings").is_err());
        assert_eq!(std::fs::read_dir(dir.join("backups")).unwrap().count(), 1);
        drop(original);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migration_halts_when_backup_storage_is_unavailable() {
        let dir = fixture_dir();
        let path = dir.join("history.sqlite3");
        let old = History::connect(&path, false).unwrap();
        old.query("CREATE TABLE readings(id INTEGER PRIMARY KEY,device TEXT,name TEXT,source TEXT,session INTEGER,at INTEGER,until INTEGER,kind TEXT,level INTEGER,charging INTEGER);
            INSERT INTO readings VALUES(1,'dev','Saved','ble',1,100,120,'percent',75,0)").unwrap();
        drop(old);
        // An inaccessible backup location takes the same failure path as a failed write.
        std::fs::write(dir.join("backups"), "blocked").unwrap();
        assert!(History::open(&path).is_err());
        let original = History::open_reader(&path).unwrap();
        assert_eq!(original.version().unwrap(), 0);
        assert_eq!(
            original.query("SELECT level FROM readings").unwrap(),
            [["75"]]
        );
        assert!(original.query("SELECT json FROM preferences").is_err());
        drop(original);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finite_retention_preview_matches_cleanup_without_mutating_before_confirmation() {
        let mut db = History::open(Path::new(":memory:")).unwrap();
        db.query(
            "INSERT INTO readings VALUES(1,'a','Alpha','ble',1,100,120,'percent',50,0),
            (2,'a','Alpha','ble',1,125,130,'percent',49,0),
            (3,'b','Beta','ble',2,200,210,'percent',47,0),
            (4,'c','Gamma','ble',3,220,230,'percent',46,0)",
        )
        .unwrap();
        let cutoff = 211;
        let preview = db.retention_impact(cutoff).unwrap();
        assert_eq!((preview.readings, preview.devices), (3, 2));
        db.record(&[], cutoff + 7 * 86400, 0).unwrap();
        assert_eq!(db.storage_counts().unwrap().readings, 4);
        db.record(&[], cutoff + 7 * 86400, 7).unwrap();
        assert_eq!(db.storage_counts().unwrap().readings, 1);
        assert_eq!(db.view(None, 0).unwrap().points[0].device, "c");
    }

    #[test]
    fn full_restore_commits_preferences_catalog_and_readings_together() {
        let dir = fixture_dir();
        let path = dir.join("backup.sqlite3");
        let restored = Settings {
            language: crate::i18n::Preference::En,
            retention: 730,
            ..Settings::default()
        };
        let source = History::open(Path::new(":memory:")).unwrap();
        source
            .query(
                "INSERT INTO device_catalog VALUES('restored','Saved','mouse');
            INSERT INTO readings VALUES(1,'restored','Saved','ble',1,100,120,'percent',67,0)",
            )
            .unwrap();
        source.backup_to(&path, &restored).unwrap();
        let mut target = History::open(Path::new(":memory:")).unwrap();
        target
            .query("INSERT INTO device_catalog VALUES('previous','Previous','other')")
            .unwrap();
        let invalid = Settings {
            retention: 2,
            ..restored.clone()
        };
        assert!(target.restore(&path, Some(&invalid)).is_err());
        assert_eq!(target.known_devices().unwrap()[0].id, "previous");
        assert_eq!(target.storage_counts().unwrap().readings, 0);
        let devices = target.restore(&path, Some(&restored)).unwrap();
        assert_eq!(devices[0].id, "restored");
        assert_eq!(target.storage_counts().unwrap().readings, 1);
        let prefs = target.load_preferences().unwrap().unwrap();
        assert_eq!(prefs.language, crate::i18n::Preference::En);
        assert_eq!(prefs.retention, 730);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn old_database_preserves_history_preferences_and_catalog_and_erases_derived_metrics() {
        let path = std::env::temp_dir().join(format!(
            "volt-health-migration-{}.sqlite3",
            std::process::id()
        ));
        let legacy = History::connect(&path, false).unwrap();
        legacy.query(
            "CREATE TABLE readings(id INTEGER PRIMARY KEY,device TEXT NOT NULL,name TEXT NOT NULL,
             source TEXT NOT NULL,session INTEGER NOT NULL,at INTEGER NOT NULL,until INTEGER NOT NULL,
             kind TEXT NOT NULL,level INTEGER NOT NULL,charging INTEGER NOT NULL);
             CREATE TABLE preferences(id INTEGER PRIMARY KEY,json TEXT NOT NULL);
             CREATE TABLE device_catalog(id TEXT PRIMARY KEY,name TEXT NOT NULL,category TEXT NOT NULL);
             INSERT INTO preferences VALUES(1,'{\"version\":4,\"retention\":30,\"devices\":{\"old\":{\"alias\":\"Original\"}}}');
             INSERT INTO device_catalog VALUES('old','Audífonos','headset');
             INSERT INTO readings VALUES
             (1,'old','Audífonos','usb',1,1000,1010,'percent',82,0),
             (2,'old','Audífonos','usb',1,1020,1320,'percent',80,0),
             (3,'old','Audífonos','usb',1,1330,1630,'percent',70,0),
             (4,'old','Audífonos','usb',1,1640,1650,'percent',60,0)"
        ).unwrap();
        drop(legacy);
        let mut migrated = History::open(&path).unwrap();
        let settings = migrated.load_preferences().unwrap().unwrap();
        assert_eq!(settings.retention, 30);
        assert_eq!(settings.devices["old"].alias, "Original");
        assert!(settings.devices["old"].battery.is_default());
        assert_eq!(migrated.known_devices().unwrap()[0].id, "old");
        let devices = BTreeMap::from([("old".into(), 0), ("device'2".into(), 0)]);
        let analyze = |db: &History| {
            db.health_analyses(&devices, 0, 2000)
                .unwrap()
                .remove("old")
                .unwrap()
                .summarize(None)
        };
        assert_eq!(analyze(&migrated).valid_sessions, 1);
        let changed = BTreeMap::from([("old".into(), 1200)]);
        let post_change = migrated
            .health_analyses(&changed, 0, 2000)
            .unwrap()
            .remove("old")
            .unwrap()
            .summarize(None);
        assert_eq!(post_change.valid_sessions, 0);
        assert_eq!(post_change.first_seen, Some(1000));
        migrated.clear(Some("old")).unwrap();
        assert_eq!(analyze(&migrated).first_seen, None);
        assert!(migrated.health_erase_epoch() > 0);
        assert_eq!(migrated.known_devices().unwrap()[0].id, "old");
        assert_eq!(migrated.load_preferences().unwrap().unwrap().retention, 30);
        drop(migrated);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn health_versions_change_only_for_relevant_new_rows_and_erasure() {
        let mut db = History::open(Path::new(":memory:")).unwrap();
        let sample = |id: &str, at, level| Device {
            id: id.into(),
            name: id.into(),
            category: "other".into(),
            source: "usb".into(),
            connection: "usb".into(),
            level: Level::Percent(level),
            charging: false,
            at,
        };
        db.record(&[sample("a", 4000, 76)], 4000, 90).unwrap();
        let initial = db.health_device_revision("a");
        db.record(&[sample("a", 4030, 76), sample("b", 4030, 80)], 4030, 90)
            .unwrap();
        assert_eq!(db.health_device_revision("a"), initial);
        let other = db.health_device_revision("b");
        db.record(&[sample("a", 4060, 73), sample("b", 4030, 80)], 4060, 90)
            .unwrap();
        assert!(db.health_device_revision("a") > initial);
        assert_eq!(db.health_device_revision("b"), other);
        db.clear(Some("a")).unwrap();
        assert_eq!(db.health_erase_epoch(), db.health_device_revision("a"));
        assert_eq!(db.health_device_revision("b"), other);
        db.clear(None).unwrap();
        assert!(db.health_device_revision("b") > other);
    }

    #[test]
    fn health_and_history_remain_bounded_at_half_and_one_million_readings() {
        let dir = fixture_dir();
        let path = dir.join("history.sqlite3");
        let history = History::open(&path).unwrap();
        for (first, count) in [(1, 125_000), (125_001, 250_000)] {
            history.query(&format!(
                "WITH RECURSIVE cycle(id) AS (SELECT {first} UNION ALL SELECT id+1 FROM cycle WHERE id<{count}),
                readings_sample(delta,duration,level) AS (VALUES (10,10,82),(30,500,80),(540,500,70),(1050,10,60))
                INSERT INTO readings (device,name,source,session,at,until,kind,level,charging)
                SELECT 'big','Prueba','usb',id,id*2000+delta,id*2000+delta+duration,'percent',level,0
                FROM cycle CROSS JOIN readings_sample")).unwrap();
            let reader = History::open_reader(&path).unwrap();
            reader.begin_read().unwrap();
            let start = std::time::Instant::now();
            let result = reader
                .health_analyses(&BTreeMap::from([("big".into(), 0)]), 0, 600_000_000)
                .unwrap()
                .remove("big")
                .unwrap()
                .summarize(None);
            let health = start.elapsed();
            assert_eq!(result.valid_sessions, count);
            assert_eq!(result.chart.len(), 12);
            let start = std::time::Instant::now();
            let panel = reader.panel_view(Some("big"), 0, None).unwrap();
            println!(
                "{} rows: Health {:.1} ms, History {:.1} ms",
                count * 4,
                health.as_secs_f64() * 1000.0,
                start.elapsed().as_secs_f64() * 1000.0
            );
            assert_eq!(panel.total_points, count * 4);
            assert_eq!(panel.sessions, count);
            assert_eq!(panel.points.len(), 1200);
            assert!((panel.hours - count as f64 * 1020.0 / 3600.0).abs() < 1e-8);
            assert_eq!(reader.panel_view(None, 0, None).unwrap().points.len(), 15);
        }
        drop(history);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn manual_backup_never_enters_hardware_history_even_alongside_hardware_of_same_id() {
        let mut db = History::open(Path::new(":memory:")).unwrap();
        let automatic = Device {
            id: "receiver:1".into(),
            name: "Receiver".into(),
            category: "headset".into(),
            source: "logitech_g733".into(),
            connection: "usb_receiver".into(),
            level: Level::Percent(78),
            charging: false,
            at: 200,
        };
        let manual = Device {
            source: "manual".into(),
            level: Level::Percent(20),
            at: 100,
            ..automatic.clone()
        };
        db.record(&[manual.clone()], 100, 0).unwrap();
        db.record(&[manual, automatic.clone()], 200, 0).unwrap();
        db.record(
            &[Device {
                level: Level::Percent(0),
                at: 230,
                ..automatic
            }],
            230,
            0,
        )
        .unwrap();
        let history = db.view(Some("receiver:1"), 0).unwrap();
        assert_eq!(history.points.len(), 2);
        assert!(history
            .points
            .iter()
            .all(|point| point.source == "logitech_g733"));
        let levels: BTreeSet<_> = history.points.iter().map(|point| point.level).collect();
        assert_eq!(levels, BTreeSet::from([0, 78]));
    }

    #[test]
    fn extended_periods_include_old_readings_in_history_and_csv() {
        let dir = fixture_dir();
        let db = History::open(&dir.join("history.sqlite3")).unwrap();
        let at = 900 * 86400;
        for age in [3, 20, 65, 160, 350, 365, 366, 729, 730, 731, 800] {
            let timestamp = at - age * 86400;
            db.query(&format!("INSERT INTO readings(device,name,source,session,at,until,kind,level,charging)
                VALUES ('device','Reading-{age}','ble',{age},{timestamp},{timestamp},'percent',75,0)")).unwrap();
        }
        assert!(period_start(731, at).is_err());
        for (days, expected) in [
            (7, 1),
            (30, 2),
            (90, 3),
            (180, 4),
            (365, 6),
            (730, 9),
            (0, 11),
        ] {
            let since = period_start(days, at).unwrap();
            let result = db.panel_view(Some("device"), since, None).unwrap();
            assert_eq!(result.total_points, expected);
            let path = dir.join(format!("range-{days}.csv"));
            db.export_csv(Some("device"), since, &path).unwrap();
            let csv = std::fs::read_to_string(&path).unwrap();
            assert_eq!(csv.lines().count(), expected + 1);
            for age in [365, 366, 729, 730, 731, 800] {
                let included = days == 0 || age <= days;
                assert_eq!(csv.contains(&format!("Reading-{age}")), included);
                assert_eq!(
                    result
                        .points
                        .iter()
                        .any(|point| point.name == format!("Reading-{age}")),
                    included
                );
            }
        }
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn streaming_export_keeps_the_full_selection_and_escapes_formula_cells() {
        let dir = fixture_dir();
        let path = dir.join("readings.csv");
        let db = History::open(Path::new(":memory:")).unwrap();
        db.query(
            "INSERT INTO readings VALUES(1,'device','=SUM(1)','ble',1,100,120,'percent',75,0),
            (2,'other','Other','ble',2,100,120,'percent',77,0)",
        )
        .unwrap();
        db.export_csv(Some("device"), 101, &path).unwrap();
        let csv = std::fs::read_to_string(&path).unwrap();
        assert!(csv.starts_with('\u{feff}'));
        assert_eq!(csv.lines().count(), 2);
        assert!(csv.contains("\"'=SUM(1)\""));
        assert!(csv.contains("1970-01-01T00:01:40.000Z"));
        assert!(!csv.contains("Other"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn panel_view_limits_recent_rows_but_estimates_from_complete_active_history() {
        let db = History::open(Path::new(":memory:")).unwrap();
        let device = "device";
        let completed_sessions = 3u64;
        let completed_rows = 100u64;
        let current_rows = 1250u64;
        let current_start = 400_000u64;
        let mut statement = String::from(
            "INSERT INTO readings(id,device,name,source,session,at,until,kind,level,charging) VALUES",
        );
        let mut next_id = 1u64;
        let mut push = |id: u64, session: u64, at: u64, until: u64, level: u8| {
            if id > 1 {
                statement.push(',');
            }
            statement.push_str(&format!(
                "({id},'{device}','Device','ble',{session},{at},{until},'percent',{level},0)"
            ));
        };
        for session in 1..=completed_sessions {
            for index in 0..completed_rows {
                let at = session * 100_000 + index * 300;
                push(
                    next_id,
                    session,
                    at,
                    at + 295,
                    (99 - index).try_into().unwrap(),
                );
                next_id += 1;
            }
        }
        for index in 0..current_rows {
            let level = match index {
                50 => 88,
                51 => 87,
                index if index + 1 == current_rows => 80,
                _ => 90,
            };
            let at = current_start + if index == 51 { 50 * 30 } else { index * 30 };
            push(next_id, 4, at, at, level);
            next_id += 1;
        }
        db.query(&statement).unwrap();

        let total = completed_sessions * completed_rows + current_rows;
        let view = db.panel_view(Some(device), 0, Some(4)).unwrap();
        assert_eq!(view.total_points, total as usize);
        assert_eq!(view.sessions, 4);
        assert_eq!(
            view.hours,
            (completed_sessions * completed_rows * 295) as f64 / 3600.0
        );
        assert_eq!(view.points.len(), 1200);
        assert!(view.points.iter().all(|point| point.session == 4));
        assert_eq!(view.points[0].at, current_start + 50 * 30);
        assert_eq!((view.points[0].level, view.points[1].level), (88, 87));
        assert_eq!(view.points[1].at, view.points[0].at);
        assert!(view.points.windows(2).all(|pair| pair[0].at <= pair[1].at));
        let last = view.points.last().unwrap();
        assert_eq!(last.at, current_start + (current_rows - 1) * 30);
        assert_eq!(last.level, 80);

        let filter = History::history_filter(Some(device), 0);
        let mut full = Vec::new();
        db.read_points(&filter, None, |point| full.push(point))
            .unwrap();
        assert_eq!(full.len(), total as usize);
        let expected = predict(&full).unwrap();
        let estimate = view.estimate.as_ref().unwrap();
        assert_eq!(
            (
                estimate.low_minutes,
                estimate.high_minutes,
                estimate.cycles,
                estimate.median_error_minutes,
                estimate.interval_coverage,
                estimate.evaluated,
            ),
            (
                expected.low_minutes,
                expected.high_minutes,
                expected.cycles,
                expected.median_error_minutes,
                expected.interval_coverage,
                expected.evaluated,
            )
        );
        assert_eq!(
            (
                estimate.low_minutes,
                estimate.high_minutes,
                estimate.cycles,
                estimate.target.as_str(),
                estimate.evaluated,
            ),
            (350, 350, 3, "10 %", 0)
        );

        assert!(db
            .panel_view(Some(device), 0, None)
            .unwrap()
            .estimate
            .is_none());
        assert!(db
            .panel_view(Some(device), 0, Some(3))
            .unwrap()
            .estimate
            .is_none());

        let cutoff = current_start;
        let limited = db.panel_view(Some(device), cutoff, Some(4)).unwrap();
        assert_eq!(limited.total_points, current_rows as usize);
        assert_eq!(limited.sessions, 1);
        assert_eq!(limited.hours, 0.0);
        assert_eq!(limited.points.len(), 1200);
        assert_eq!(limited.points, view.points);
        assert!(limited.estimate.is_none());

        let later = current_start + 52 * 30;
        let tail = db.panel_view(Some(device), later, Some(4)).unwrap();
        assert_eq!(tail.total_points, (current_rows - 52) as usize);
        assert_eq!(tail.points.len(), (current_rows - 52) as usize);
        assert_eq!(tail.points[0].at, later);
        assert_eq!(tail.points[0].level, 90);
        assert!(tail.estimate.is_none());
    }

    #[test]
    fn panel_filter_and_csv_preserve_quoted_identifiers_and_escape_formula_names() {
        let dir = fixture_dir();
        let db = History::open(Path::new(":memory:")).unwrap();
        let id = "dev'1,\"x\"";
        let name = "=SUM(\"x\")";
        let quoted_id = quote(id);
        let quoted_name = quote(name);
        db.query(&format!(
            "INSERT INTO readings VALUES
             (1,{quoted_id},{quoted_name},'ble',1,100,120,'percent',75,0),
             (2,'other','Other','ble',2,130,140,'percent',50,1)"
        ))
        .unwrap();
        let before = db.query("SELECT * FROM readings ORDER BY id").unwrap();
        let counts = db.storage_counts().unwrap();

        let view = db.panel_view(Some(id), 0, None).unwrap();
        assert_eq!(
            view.devices,
            [
                (id.to_owned(), name.to_owned()),
                ("other".to_owned(), "Other".to_owned())
            ]
        );
        assert_eq!(
            (view.total_points, view.sessions, view.points.len()),
            (1, 1, 1)
        );
        let point = &view.points[0];
        assert_eq!((point.device.as_str(), point.name.as_str()), (id, name));
        assert_eq!(
            (
                point.source.as_str(),
                point.session,
                point.at,
                point.until,
                point.kind.as_str(),
                point.level,
                point.charging,
            ),
            ("ble", 1, 100, 120, "percent", 75, false)
        );

        let path = dir.join("readings.csv");
        db.export_csv(Some(id), 0, &path).unwrap();
        let csv = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            csv,
            "\u{feff}Dispositivo,Nombre,Fuente,Sesión,Inicio UTC,Fin UTC,Tipo,Nivel,Cargando\r\n\
             \"dev'1,\"\"x\"\"\",\"'=SUM(\"\"x\"\")\",\"ble\",\"1\",\
             \"1970-01-01T00:01:40.000Z\",\"1970-01-01T00:02:00.000Z\",\
             \"percent\",\"75\",\"no\""
        );
        assert!(!csv.contains("Other"));
        assert_eq!(
            db.query("SELECT * FROM readings ORDER BY id").unwrap(),
            before
        );
        let after = db.storage_counts().unwrap();
        assert_eq!(
            (after.readings, after.devices),
            (counts.readings, counts.devices)
        );
        assert_eq!((after.readings, after.devices), (2, 2));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn empty_or_failed_streams_finalize_statements_without_blocking_writers() {
        let dir = fixture_dir();
        let path = dir.join("history.sqlite3");
        let db = History::open(&path).unwrap();
        db.query(
            "INSERT INTO readings VALUES
             (1,'device','Device','ble',1,100,120,'percent',75,0),
             (2,'device','Device','ble',1,130,150,'percent',70,0)",
        )
        .unwrap();
        db.query("PRAGMA journal_mode=DELETE").unwrap();
        let writer = History::connect(&path, false).unwrap();

        let mut empty = Vec::new();
        db.read_points("device='missing'", None, |point| empty.push(point))
            .unwrap();
        assert!(empty.is_empty());
        writer
            .query("UPDATE readings SET level=71 WHERE id=1")
            .unwrap();

        let mut partial = Vec::new();
        let error = db
            .read_points(
                "abs(CASE WHEN id=2 THEN (-9223372036854775807 - 1) ELSE 1 END)=1",
                None,
                |point| partial.push(point),
            )
            .unwrap_err();
        assert!(!error.is_empty());
        assert_eq!(partial.len(), 1);
        assert_eq!(partial[0].level, 71);
        writer
            .query("UPDATE readings SET level=72 WHERE id=2")
            .unwrap();

        assert!(db
            .read_points("device='unterminated", None, |_| {})
            .is_err());
        writer
            .query("UPDATE readings SET level=73 WHERE id=1")
            .unwrap();
        assert_eq!(
            db.query("SELECT level FROM readings ORDER BY id").unwrap(),
            [["73"], ["72"]]
        );
        drop(writer);
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn training_quantiles_match_direct_sorting_with_ties() {
        let readings = [20.0, 10.0, 25.0, 10.0, 30.0, 20.0, 10.0, 33.0];
        let mut tree = TrainingQuantiles::new(&readings);
        for (index, value) in readings.iter().copied().enumerate() {
            tree.insert(value);
            for q in [0.1, 0.5, 0.9] {
                assert_eq!(
                    tree.quantile(index + 1, q),
                    quantile(&readings[..=index], q)
                );
            }
        }
    }

    #[test]
    #[ignore = "medición manual, incluye un historial sintético grande"]
    fn card_series_lock_cost() {
        use std::{sync::Mutex, time::Instant};

        let path = std::env::temp_dir().join(format!("volt-lock-{}.sqlite3", std::process::id()));
        let history = Mutex::new(History::open(&path).unwrap());
        for (device_count, rows_per_device) in [(4, 240), (24, 7200)] {
            let devices: Vec<_> = (1..=device_count)
                .map(|id| Device {
                    id: format!("device:{id}"),
                    name: "Test".into(),
                    category: "headset".into(),
                    connection: "wireless".into(),
                    source: "ble".into(),
                    level: Level::Percent(50),
                    charging: false,
                    at: rows_per_device * 30,
                })
                .collect();
            {
                let db = history.lock().unwrap();
                db.query("DELETE FROM readings").unwrap();
                db.query(&format!(
                    "WITH RECURSIVE devices(d) AS (SELECT 1 UNION ALL SELECT d+1 FROM devices WHERE d<{device_count}),
                     samples(r) AS (SELECT 1 UNION ALL SELECT r+1 FROM samples WHERE r<{rows_per_device})
                     INSERT INTO readings(device,name,source,session,at,until,kind,level,charging)
                     SELECT 'device:'||d,'Test','ble',d,r*30,r*30+29,'percent',100-r%51,0
                     FROM devices CROSS JOIN samples"
                )).unwrap();
            }
            for run in 1..=5 {
                let reader = History::open_reader(&path).unwrap();
                let db = history.lock().unwrap();
                let started = Instant::now();
                reader.begin_read().unwrap();
                let mut series = db.active_card_series(&devices);
                drop(db);
                let locked = started.elapsed().as_secs_f64() * 1000.0;
                let started = Instant::now();
                let last = reader.latest_devices().unwrap();
                reader.read_card_series(&mut series, 0).unwrap();
                let query = started.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(last.len(), device_count);
                assert_eq!(
                    series.values().map(|card| card.points.len()).sum::<usize>(),
                    device_count * rows_per_device as usize
                );
                println!(
                    "devices={device_count} rows={rows_per_device} run={run} lock_ms={locked:.3} query_ms={query:.3}"
                );
            }
        }
        drop(history);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn unlimited_history_and_backup_restore_preserve_data() {
        let at = 100;
        let device = Device {
            id: "backup-test".into(),
            name: "Name Ω".into(),
            category: "mouse".into(),
            source: "ble".into(),
            connection: "simulation".into(),
            level: Level::Percent(80),
            charging: false,
            at,
        };
        let mut source = History::open(Path::new(":memory:")).unwrap();
        source.remember_device(&KnownDevice::from(&device)).unwrap();
        source.record(std::slice::from_ref(&device), at, 0).unwrap();
        source.record(&[], at + 366 * 86400, 0).unwrap();
        assert_eq!(source.view(None, 0).unwrap().points.len(), 1);
        let settings = Settings::default();
        let backup = crate::backup::unique_path(&std::env::temp_dir(), "radar-test-backup");
        source.backup_to(&backup, &settings).unwrap();
        let mut target = History::open(Path::new(":memory:")).unwrap();
        let mut original = device.clone();
        original.id = "original".into();
        target.record(&[original], at, 0).unwrap();
        target
            .save_preferences(&Settings {
                retention: 30,
                ..settings.clone()
            })
            .unwrap();
        target.restore_readings(&backup).unwrap();
        let restored = target.view(None, 0).unwrap();
        assert_eq!(restored.points.len(), 1);
        assert_eq!(restored.points[0].name, "Name Ω");
        assert_eq!(target.load_preferences().unwrap().unwrap().retention, 30);
        target
            .record(
                &[Device {
                    at: at + 60,
                    ..device.clone()
                }],
                at + 60,
                0,
            )
            .unwrap();
        assert_eq!(target.view(None, 0).unwrap().points.len(), 2);
        assert!(target
            .known_devices()
            .unwrap()
            .iter()
            .any(|d| d.id == "backup-test"));
        let malformed = crate::backup::unique_path(&std::env::temp_dir(), "radar-invalid-backup");
        std::fs::write(&malformed, b"invalid").unwrap();
        assert!(target.restore_readings(&malformed).is_err());
        assert_eq!(target.view(None, 0).unwrap().points.len(), 2);
        std::fs::remove_file(backup).unwrap();
        std::fs::remove_file(malformed).unwrap();
    }

    #[test]
    fn recent_battery_time_needs_two_continuous_drops() {
        let point = |at, until, level| Point {
            device: "headset".into(),
            name: "Audífonos".into(),
            source: "usb".into(),
            session: 1,
            at,
            until,
            kind: "percent".into(),
            level,
            charging: false,
        };
        let mut points = vec![
            point(100, 380, 84),
            point(400, 680, 82),
            point(700, 700, 80),
        ];
        let estimate = recent_battery_time(&points).unwrap();
        assert_eq!((estimate.low_minutes, estimate.high_minutes), (175, 175));
        assert_eq!(estimate.target, "10 %");
        assert!(recent_battery_time(&points[1..]).is_none());
        points[0].until = 200;
        assert!(recent_battery_time(&points).is_none());
    }

    #[test]
    fn card_series_keeps_each_devices_full_readings_and_invalidates_after_clear() {
        let path =
            std::env::temp_dir().join(format!("volt-card-series-{}.sqlite3", std::process::id()));
        let mut db = History::open(&path).unwrap();
        let mut headset = Device {
            id: "headset'1".into(),
            name: "Audífonos".into(),
            category: "headset".into(),
            connection: "wireless".into(),
            source: "ble".into(),
            level: Level::Percent(80),
            charging: false,
            at: 100,
        };
        let mut pad = Device {
            id: "pad".into(),
            level: Level::Tier(2),
            ..headset.clone()
        };
        for step in 0..120 {
            headset.at = 100 + step * 30;
            headset.level = Level::Percent(95 - (step / 4) as u8);
            pad.at = headset.at;
            db.record(&[headset.clone(), pad.clone()], headset.at, 90)
                .unwrap();
        }
        let devices = [headset.clone(), pad.clone()];
        let reader = History::open_reader(&path).unwrap();
        reader.begin_read().unwrap();
        let mut cards = db.active_card_series(&devices);
        db.clear(Some(&headset.id)).unwrap();
        reader.read_card_series(&mut cards, 100).unwrap();
        let readings = &cards[&headset.id];
        assert_eq!(readings.points.len(), 30);
        assert_eq!(readings.points.last().unwrap().level, 66);
        assert!(readings.battery_time(&headset).is_some());
        assert_eq!(cards[&pad.id].points.len(), 1);
        assert_eq!(cards[&pad.id].points[0].kind, "tier");
        drop(reader);
        let reader = History::open_reader(&path).unwrap();
        reader.begin_read().unwrap();
        let mut cards = db.active_card_series(&devices);
        reader.read_card_series(&mut cards, 100).unwrap();
        assert!(cards[&headset.id].battery_time(&headset).is_none());
        assert_eq!(cards[&pad.id].points.len(), 1);
        drop(reader);
        drop(db);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn card_series_matches_row_reference_for_empty_ids_repeats_cutoff_and_reload() {
        let dir = fixture_dir();
        let path = dir.join("history.sqlite3");
        let mut db = History::open(&path).unwrap();
        let mut headset = Device {
            id: "headset'1".into(),
            name: "Audífonos".into(),
            category: "headset".into(),
            connection: "wireless".into(),
            source: "ble".into(),
            level: Level::Percent(80),
            charging: false,
            at: 100,
        };
        let mut pad = Device {
            id: "pad".into(),
            name: "Mando".into(),
            category: "controller".into(),
            connection: "wireless".into(),
            source: "xinput".into(),
            level: Level::Tier(2),
            charging: false,
            at: 100,
        };
        for step in 0..120 {
            headset.at = 100 + step * 30;
            headset.level = Level::Percent(95 - (step / 4) as u8);
            pad.at = headset.at;
            db.record(&[headset.clone(), pad.clone()], headset.at, 90)
                .unwrap();
        }
        db.query(
            "INSERT INTO readings(id,device,name,source,session,at,until,kind,level,charging) VALUES
             (9001,'extra''id','Extra','ble',900,900,999,'percent',71,0),
             (9002,'extra''id','Extra','ble',900,1000,1000,'percent',70,0),
             (9003,'extra''id','Extra','ble',900,1000,1000,'percent',69,0),
             (9004,'extra''id','Extra','ble',900,1001,1001,'percent',68,1),
             (9005,'other','Other','ble',901,1000,1000,'percent',60,0)",
        )
        .unwrap();
        let extra = Device {
            id: "extra'id".into(),
            ..pad.clone()
        };
        let empty = Device {
            id: "missing".into(),
            ..pad.clone()
        };
        let devices = [headset.clone(), pad.clone(), extra.clone(), empty.clone()];
        let ids = devices
            .iter()
            .map(|device| quote(&device.id))
            .collect::<Vec<_>>()
            .join(",");
        let compare = |db: &History, reader: &History, since: u64| {
            let mut expected = db.active_card_series(&devices);
            let rows = db
                .query(&format!(
                    "SELECT device,name,source,session,at,until,kind,level,charging
                 FROM readings WHERE until>={since} AND device IN ({ids}) ORDER BY at,id"
                ))
                .unwrap();
            for point in rows
                .iter()
                .filter_map(|row| History::point(|col| &row[col as usize]))
            {
                if let Some(series) = expected.get_mut(&point.device) {
                    series.points.push(point);
                }
            }
            let mut actual = db.active_card_series(&devices);
            reader.read_card_series(&mut actual, since).unwrap();
            assert_eq!(actual.len(), expected.len());
            for device in &devices {
                let (actual_card, expected_card) = (&actual[&device.id], &expected[&device.id]);
                assert_eq!(actual_card.active_session, expected_card.active_session);
                assert_eq!(actual_card.points, expected_card.points);
                assert_eq!(
                    actual_card.battery_time(device),
                    expected_card.battery_time(device)
                );
            }
            actual
        };
        let mut empty_series = BTreeMap::new();
        db.read_card_series(&mut empty_series, 0).unwrap();
        assert!(empty_series.is_empty());
        let reader = History::open_reader(&path).unwrap();
        reader.begin_read().unwrap();
        let full = compare(&db, &reader, 0);
        assert!(full[&headset.id].battery_time(&headset).is_some());
        assert!(full[&empty.id].points.is_empty());
        assert_eq!(full[&extra.id].points.len(), 4);
        let cutoff = compare(&db, &reader, 1000);
        assert_eq!(
            cutoff[&extra.id]
                .points
                .iter()
                .map(|p| p.level)
                .collect::<Vec<_>>(),
            [70, 69, 68]
        );
        let later = compare(&db, &reader, 5000);
        assert!(later[&headset.id].points.is_empty());
        assert!(later[&extra.id].points.is_empty());
        drop(reader);
        drop(db);

        let db = History::open(&path).unwrap();
        let reader = History::open_reader(&path).unwrap();
        reader.begin_read().unwrap();
        compare(&db, &reader, 0);
        drop(reader);
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn battery_history_accepts_external_strings_with_nul_bytes() {
        let mut db = History::open(Path::new(":memory:")).unwrap();
        let device = Device {
            id: "hid:abc\0def".into(),
            name: "O'Brien\0 Gamepad".into(),
            category: "controller".into(),
            source: "windows_hid".into(),
            connection: "wireless".into(),
            level: Level::Percent(50),
            charging: false,
            at: 100,
        };
        db.record(std::slice::from_ref(&device), 100, 90).unwrap();
        let view = db.view(Some(&device.id), 0).unwrap();
        assert_eq!(view.points.len(), 1);
        assert_eq!(view.points[0].name, "O'Brien� Gamepad");
    }
    fn tier(session: i64, level: u8, offset: u64, until: u64) -> Point {
        Point {
            device: "xinput:0".into(),
            name: "Xbox".into(),
            source: "xinput".into(),
            session,
            at: session as u64 * 10000 + offset,
            until: session as u64 * 10000 + until,
            kind: "tier".into(),
            level,
            charging: false,
        }
    }
    #[test]
    fn tier_math_requires_three_complete_cycles_and_reports_holdout() {
        let mut rows = Vec::new();
        for i in 1..=5 {
            rows.extend([
                tier(i, 3, 0, 350),
                tier(i, 2, 360, 1000),
                tier(i, 1, 1010, 1300),
                tier(i, 0, 1310, 1420),
            ]);
            let mut trial = rows.clone();
            trial.extend([tier(6, 3, 0, 350), tier(6, 2, 360, 425)]);
            if i < 3 {
                assert!(predict(&trial).is_none());
            } else {
                let estimate = predict(&trial).unwrap();
                assert_eq!(estimate.cycles, i as usize);
                assert_eq!(estimate.evaluated, i as usize - 3);
                assert_eq!(estimate.target, "Crítica");
                assert!((14..=15).contains(&estimate.low_minutes));
            }
        }
    }
    #[test]
    fn percentages_require_comparable_discharges_and_an_active_sample() {
        let cycle = |id: i64, last: u8| {
            (last..=100)
                .rev()
                .step_by(10)
                .enumerate()
                .map(move |(i, level)| {
                    let at = id as u64 * 10000 + i as u64 * 300;
                    Point {
                        device: "mouse".into(),
                        name: "Mouse".into(),
                        source: "ble".into(),
                        session: id,
                        at,
                        until: at + 295,
                        kind: "percent".into(),
                        level,
                        charging: false,
                    }
                })
        };
        let current = Point {
            level: 45,
            ..cycle(6, 0).next().unwrap()
        };
        let mut rows: Vec<_> = cycle(1, 10)
            .chain(cycle(2, 10))
            .chain(cycle(3, 50))
            .collect();
        rows.push(current.clone());
        assert!(predict(&rows).is_none());
        rows.pop();
        rows.extend(cycle(4, 10));
        rows.push(current);
        let estimate = predict(&rows).unwrap();
        assert_eq!(estimate.target, "10 %");
        assert_eq!(estimate.cycles, 3);
        assert_eq!((estimate.low_minutes, estimate.high_minutes), (17, 18));
        rows.last_mut().unwrap().charging = true;
        assert!(predict(&rows).is_none());
    }
    #[test]
    fn sqlite_coalesces_and_excludes_examples() {
        let mut db = History::open(Path::new(":memory:")).unwrap();
        let mut d = Device {
            id: "real".into(),
            name: "L'équipe".into(),
            source: "xinput".into(),
            category: "controller".into(),
            connection: "wireless".into(),
            level: Level::Tier(2),
            charging: false,
            at: 100,
        };
        db.record(&[d.clone()], 100, 90).unwrap();
        d.at = 105;
        db.record(&[d.clone()], 105, 90).unwrap();
        d.source = "demo".into();
        db.record(&[d], 106, 90).unwrap();
        let view = db.view(None, 0).unwrap();
        assert_eq!(view.points.len(), 1);
        assert_eq!(view.points[0].until, 105);
        db.clear(Some("real")).unwrap();
        assert!(db.view(None, 0).unwrap().points.is_empty());
    }

    #[test]
    fn battery_replacement_splits_on_the_next_fresh_reading() {
        let mut db = History::open(Path::new(":memory:")).unwrap();
        let mut device = Device {
            id: "pad".into(),
            name: "Mando".into(),
            source: "xinput".into(),
            category: "controller".into(),
            connection: "wireless".into(),
            level: Level::Tier(2),
            charging: false,
            at: 100,
        };
        db.record(std::slice::from_ref(&device), 100, 90).unwrap();
        db.split_next(&device.id);
        db.record(std::slice::from_ref(&device), 110, 90).unwrap();
        assert_eq!(db.view(Some(&device.id), 0).unwrap().sessions, 1);
        device.at = 130;
        db.record(std::slice::from_ref(&device), 130, 90).unwrap();
        let view = db.view(Some(&device.id), 0).unwrap();
        assert_eq!(view.sessions, 2);
        assert_eq!(view.points[0].until, 100);
        assert_eq!(view.points[1].at, 130);
    }

    #[test]
    fn known_devices_survive_without_battery_readings() {
        let mut db = History::open(Path::new(":memory:")).unwrap();
        let mut device = KnownDevice {
            id: "usb:headset".into(),
            name: "L'équipe".into(),
            category: "headset".into(),
        };
        db.remember_device(&device).unwrap();
        device.name = "G733 Gaming Headset".into();
        db.remember_device(&device).unwrap();
        db.clear(None).unwrap();
        assert!(db.latest_devices().unwrap().is_empty());
        assert_eq!(db.known_devices().unwrap(), vec![device]);
    }

    #[test]
    fn legacy_backup_without_navigation_fields_restores_defaults_and_preserves_retention_language()
    {
        use crate::domain::{DeviceOptions, Navigation};
        let dir = tempfile::tempdir().unwrap();
        let backup_path = dir.path().join("legacy.sqlite3");
        let target_path = dir.path().join("history.sqlite3");
        let at = 1_700_000_000;
        let old_settings = Settings {
            retention: 180,
            language: crate::i18n::Preference::En,
            ..Settings::default()
        };
        let mut old_json = serde_json::to_value(&old_settings).unwrap();
        {
            let fields = old_json.as_object_mut().unwrap();
            assert!(fields.remove("navigation").is_some());
            assert!(fields.remove("rail_expanded").is_some());
            fields.insert(
                "devices".into(),
                serde_json::json!({
                    "legacy:mouse": DeviceOptions {
                        alias: "Alias heredado".into(),
                        hidden: true,
                        ..DeviceOptions::default()
                    }
                }),
            );
        }
        let old_json = serde_json::to_string(&old_json).unwrap();
        assert!(!old_json.contains("navigation"));
        assert!(!old_json.contains("rail_expanded"));
        let device = Device {
            id: "legacy:mouse".into(),
            name: "Legacy mouse".into(),
            category: "mouse".into(),
            source: "ble".into(),
            connection: "wireless".into(),
            level: Level::Percent(67),
            charging: false,
            at,
        };
        {
            let mut legacy = History::open(&backup_path).unwrap();
            legacy.remember_device(&KnownDevice::from(&device)).unwrap();
            legacy.record(std::slice::from_ref(&device), at, 0).unwrap();
            legacy
                .query(&format!(
                    "INSERT OR REPLACE INTO preferences VALUES (1,{})",
                    quote(&old_json)
                ))
                .unwrap();
        }
        assert!(History::validate_backup(&backup_path).is_ok());
        let loaded = History::open_reader(&backup_path)
            .unwrap()
            .load_preferences()
            .unwrap()
            .unwrap();
        loaded.validate().unwrap();
        assert_eq!(loaded.navigation, Navigation::Dock);
        assert!(!loaded.rail_expanded);
        assert_eq!(loaded.retention, 180);
        assert_eq!(loaded.language, crate::i18n::Preference::En);
        assert_eq!(loaded.devices["legacy:mouse"].alias, "Alias heredado");
        assert!(loaded.devices["legacy:mouse"].hidden);

        let previous_target = Settings {
            navigation: Navigation::Rail,
            rail_expanded: true,
            retention: 90,
            language: crate::i18n::Preference::Es,
            ..Settings::default()
        };
        {
            let target = History::open(&target_path).unwrap();
            target.save_preferences(&previous_target).unwrap();
        }
        {
            let mut target = History::open(&target_path).unwrap();
            target.restore(&backup_path, Some(&loaded)).unwrap();
        }
        let reopened = History::open(&target_path).unwrap();
        let saved = reopened.load_preferences().unwrap().unwrap();
        saved.validate().unwrap();
        assert_eq!(saved.navigation, Navigation::Dock);
        assert!(!saved.rail_expanded);
        assert_eq!(saved.retention, 180);
        assert_eq!(saved.language, crate::i18n::Preference::En);
        assert_eq!(saved.devices["legacy:mouse"].alias, "Alias heredado");
        assert!(saved.devices["legacy:mouse"].hidden);
        let view = reopened.panel_view(None, 0, None).unwrap();
        assert_eq!((view.total_points, view.sessions), (1, 1));
        assert_eq!(view.points[0].name, "Legacy mouse");
        assert_eq!(view.points[0].level, 67);
    }

    #[test]
    fn settings_fallback_survives_clearing_history() {
        let mut db = History::open(Path::new(":memory:")).unwrap();
        let mut settings = Settings::default();
        settings.profiles[0].name = "Volt d'essai".into();
        db.save_preferences(&settings).unwrap();
        db.clear(None).unwrap();
        let restored = db.load_preferences().unwrap().unwrap();
        assert_eq!(restored.profiles[0].name, settings.profiles[0].name);
    }
}
