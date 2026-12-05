pub const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS tracks (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    artist TEXT,
    album TEXT,
    duration_ms INTEGER DEFAULT 0,
    file_path TEXT NOT NULL UNIQUE,
    file_size INTEGER DEFAULT 0,
    sha256 TEXT NOT NULL,
    format TEXT NOT NULL,
    sample_rate INTEGER,
    bit_depth INTEGER,
    channels INTEGER,
    bitrate INTEGER,
    material_type TEXT DEFAULT '一般歌曲',
    source TEXT DEFAULT '個人收藏',
    license_type TEXT DEFAULT '個人使用',
    license_url TEXT,
    license_proof TEXT,
    ai_tool TEXT,
    ai_prompt TEXT,
    ai_date TEXT,
    rating INTEGER DEFAULT 0,
    notes TEXT,
    status TEXT DEFAULT 'normal',
    primary_version_id TEXT,
    waveform_data TEXT,
    cover_path TEXT,
    lyrics TEXT,
    play_count INTEGER DEFAULT 0,
    last_played_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tracks_file_path ON tracks(file_path);
CREATE INDEX IF NOT EXISTS idx_tracks_sha256 ON tracks(sha256);
CREATE INDEX IF NOT EXISTS idx_tracks_material_type ON tracks(material_type);
CREATE INDEX IF NOT EXISTS idx_tracks_source ON tracks(source);
CREATE INDEX IF NOT EXISTS idx_tracks_status ON tracks(status);
CREATE INDEX IF NOT EXISTS idx_tracks_format ON tracks(format);

CREATE TABLE IF NOT EXISTS tags (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    category TEXT DEFAULT 'Custom',
    color TEXT DEFAULT '#6366f1',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS track_tags (
    track_id TEXT NOT NULL,
    tag_id TEXT NOT NULL,
    PRIMARY KEY(track_id, tag_id),
    FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE,
    FOREIGN KEY(tag_id) REFERENCES tags(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS playlists (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT,
    is_smart INTEGER DEFAULT 0,
    rules_json TEXT,
    cover_path TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS playlist_tracks (
    playlist_id TEXT NOT NULL,
    track_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    added_at TEXT NOT NULL,
    PRIMARY KEY(playlist_id, track_id),
    FOREIGN KEY(playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
    FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS favorites (
    track_id TEXT PRIMARY KEY,
    added_at TEXT NOT NULL,
    FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS play_history (
    id TEXT PRIMARY KEY,
    track_id TEXT NOT NULL,
    played_at TEXT NOT NULL,
    duration_played_ms INTEGER DEFAULT 0,
    completed INTEGER DEFAULT 0,
    FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS track_versions (
    id TEXT PRIMARY KEY,
    track_id TEXT NOT NULL,
    version_type TEXT NOT NULL, -- original, modified, remix, derivative
    version_name TEXT NOT NULL,
    file_path TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    notes TEXT,
    is_primary INTEGER DEFAULT 0,
    created_at TEXT NOT NULL,
    FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS project_usages (
    id TEXT PRIMARY KEY,
    track_id TEXT NOT NULL,
    project_name TEXT NOT NULL,
    project_role TEXT,
    usage_date TEXT NOT NULL,
    notes TEXT,
    FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS workspaces (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    icon TEXT DEFAULT 'Layout',
    view_mode TEXT DEFAULT 'list',
    columns_json TEXT NOT NULL,
    sort_json TEXT,
    filters_json TEXT,
    is_default INTEGER DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scan_folders (
    id TEXT PRIMARY KEY,
    folder_path TEXT NOT NULL UNIQUE,
    is_recursive INTEGER DEFAULT 1,
    last_scanned_at TEXT,
    file_count INTEGER DEFAULT 0,
    enabled INTEGER DEFAULT 1
);

CREATE TABLE IF NOT EXISTS backup_records (
    id TEXT PRIMARY KEY,
    backup_path TEXT NOT NULL,
    backup_type TEXT NOT NULL,
    track_count INTEGER DEFAULT 0,
    size_bytes INTEGER DEFAULT 0,
    sha256 TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

pub const CURRENT_SCHEMA_VERSION: i32 = 1;

pub const V1_MIGRATION_SQL: &str = r#"
ALTER TABLE tracks ADD COLUMN album_artist TEXT;
ALTER TABLE tracks ADD COLUMN track_number INTEGER;
ALTER TABLE tracks ADD COLUMN track_total INTEGER;
ALTER TABLE tracks ADD COLUMN disc_number INTEGER;
ALTER TABLE tracks ADD COLUMN disc_total INTEGER;
ALTER TABLE tracks ADD COLUMN release_year INTEGER;
ALTER TABLE tracks ADD COLUMN release_date TEXT;
ALTER TABLE tracks ADD COLUMN file_modified_time_ms INTEGER;
ALTER TABLE tracks ADD COLUMN metadata_scanned_at TEXT;

CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album COLLATE NOCASE);
CREATE INDEX IF NOT EXISTS idx_tracks_album_artist ON tracks(album_artist COLLATE NOCASE) WHERE album_artist IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist COLLATE NOCASE);
CREATE INDEX IF NOT EXISTS idx_tracks_album_order ON tracks(album COLLATE NOCASE, disc_number, track_number);
CREATE INDEX IF NOT EXISTS idx_tracks_release_year ON tracks(release_year DESC);
CREATE INDEX IF NOT EXISTS idx_tracks_metadata_scanned_at ON tracks(metadata_scanned_at);
"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnSpec {
    pub name: &'static str,
    pub col_type: &'static str,
    pub not_null: bool,
    pub forbid_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexColumnSpec {
    pub target: &'static str,
    pub is_expression: bool,
    pub desc: bool,
    pub collation: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexSpec {
    pub table: &'static str,
    pub name: Option<&'static str>,
    pub unique: bool,
    pub partial_where: Option<&'static str>,
    pub columns: &'static [IndexColumnSpec],
}

pub const V0_REQUIRED_TABLES: &[&str] = &[
    "tracks",
    "tags",
    "track_tags",
    "playlists",
    "playlist_tracks",
    "favorites",
    "play_history",
    "track_versions",
    "project_usages",
    "workspaces",
    "scan_folders",
    "backup_records",
    "app_settings",
];

pub const V0_TRACK_COLUMNS: &[ColumnSpec] = &[
    ColumnSpec {
        name: "id",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "title",
        col_type: "TEXT",
        not_null: true,
        forbid_default: false,
    },
    ColumnSpec {
        name: "artist",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "album",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "duration_ms",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "file_path",
        col_type: "TEXT",
        not_null: true,
        forbid_default: false,
    },
    ColumnSpec {
        name: "file_size",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "sha256",
        col_type: "TEXT",
        not_null: true,
        forbid_default: false,
    },
    ColumnSpec {
        name: "format",
        col_type: "TEXT",
        not_null: true,
        forbid_default: false,
    },
    ColumnSpec {
        name: "sample_rate",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "bit_depth",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "channels",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "bitrate",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "material_type",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "source",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "license_type",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "license_url",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "license_proof",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "ai_tool",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "ai_prompt",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "ai_date",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "rating",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "notes",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "status",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "primary_version_id",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "waveform_data",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "cover_path",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "lyrics",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "play_count",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "last_played_at",
        col_type: "TEXT",
        not_null: false,
        forbid_default: false,
    },
    ColumnSpec {
        name: "created_at",
        col_type: "TEXT",
        not_null: true,
        forbid_default: false,
    },
    ColumnSpec {
        name: "updated_at",
        col_type: "TEXT",
        not_null: true,
        forbid_default: false,
    },
];

pub const V1_NEW_TRACK_COLUMNS: &[ColumnSpec] = &[
    ColumnSpec {
        name: "album_artist",
        col_type: "TEXT",
        not_null: false,
        forbid_default: true,
    },
    ColumnSpec {
        name: "track_number",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: true,
    },
    ColumnSpec {
        name: "track_total",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: true,
    },
    ColumnSpec {
        name: "disc_number",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: true,
    },
    ColumnSpec {
        name: "disc_total",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: true,
    },
    ColumnSpec {
        name: "release_year",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: true,
    },
    ColumnSpec {
        name: "release_date",
        col_type: "TEXT",
        not_null: false,
        forbid_default: true,
    },
    ColumnSpec {
        name: "file_modified_time_ms",
        col_type: "INTEGER",
        not_null: false,
        forbid_default: true,
    },
    ColumnSpec {
        name: "metadata_scanned_at",
        col_type: "TEXT",
        not_null: false,
        forbid_default: true,
    },
];

pub const V0_TRACK_INDEXES: &[IndexSpec] = &[
    IndexSpec {
        table: "tracks",
        name: None, // UNIQUE constraint on tracks(file_path)
        unique: true,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "file_path",
            is_expression: false,
            desc: false,
            collation: "BINARY",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_file_path"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "file_path",
            is_expression: false,
            desc: false,
            collation: "BINARY",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_sha256"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "sha256",
            is_expression: false,
            desc: false,
            collation: "BINARY",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_material_type"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "material_type",
            is_expression: false,
            desc: false,
            collation: "BINARY",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_source"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "source",
            is_expression: false,
            desc: false,
            collation: "BINARY",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_status"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "status",
            is_expression: false,
            desc: false,
            collation: "BINARY",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_format"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "format",
            is_expression: false,
            desc: false,
            collation: "BINARY",
        }],
    },
];

pub const V1_NEW_TRACK_INDEXES: &[IndexSpec] = &[
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_album"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "album",
            is_expression: false,
            desc: false,
            collation: "NOCASE",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_album_artist"),
        unique: false,
        partial_where: Some("album_artist IS NOT NULL"),
        columns: &[IndexColumnSpec {
            target: "album_artist",
            is_expression: false,
            desc: false,
            collation: "NOCASE",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_artist"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "artist",
            is_expression: false,
            desc: false,
            collation: "NOCASE",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_album_order"),
        unique: false,
        partial_where: None,
        columns: &[
            IndexColumnSpec {
                target: "album",
                is_expression: false,
                desc: false,
                collation: "NOCASE",
            },
            IndexColumnSpec {
                target: "disc_number",
                is_expression: false,
                desc: false,
                collation: "BINARY",
            },
            IndexColumnSpec {
                target: "track_number",
                is_expression: false,
                desc: false,
                collation: "BINARY",
            },
        ],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_release_year"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "release_year",
            is_expression: false,
            desc: true,
            collation: "BINARY",
        }],
    },
    IndexSpec {
        table: "tracks",
        name: Some("idx_tracks_metadata_scanned_at"),
        unique: false,
        partial_where: None,
        columns: &[IndexColumnSpec {
            target: "metadata_scanned_at",
            is_expression: false,
            desc: false,
            collation: "BINARY",
        }],
    },
];

#[derive(Debug, Clone)]
struct ActualColumnInfo {
    name: String,
    col_type: String,
    not_null: bool,
    dflt_value: Option<String>,
    pk: i64,
}

#[derive(Debug, Clone)]
struct ActualIndexListEntry {
    name: String,
    unique: bool,
    partial: bool,
}

#[derive(Debug, Clone)]
struct ActualIndexXInfoEntry {
    cid: i64,
    name: Option<String>,
    desc: bool,
    coll: String,
    key: bool,
}

fn read_table_columns(
    conn: &rusqlite::Connection,
    table: &str,
) -> std::result::Result<Vec<ActualColumnInfo>, String> {
    let sql = format!("PRAGMA table_info(\"{}\")", table.replace('"', "\"\""));
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("Failed to inspect table {}: {}", table, e))?;
    let rows = stmt
        .query_map([], |r| {
            let not_null_int: i64 = r.get(3)?;
            Ok(ActualColumnInfo {
                name: r.get(1)?,
                col_type: r.get(2)?,
                not_null: not_null_int != 0,
                dflt_value: r.get(4)?,
                pk: r.get(5)?,
            })
        })
        .map_err(|e| format!("Failed to read table_info for {}: {}", table, e))?;

    let mut cols = Vec::new();
    for r in rows {
        cols.push(r.map_err(|e| format!("Row error in table_info for {}: {}", table, e))?);
    }
    Ok(cols)
}

fn verify_columns(
    conn: &rusqlite::Connection,
    table: &str,
    specs: &[ColumnSpec],
) -> std::result::Result<(), String> {
    let actual_cols = read_table_columns(conn, table)?;
    for spec in specs {
        let found = actual_cols
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(spec.name))
            .ok_or_else(|| format!("Missing column '{}.{}'", table, spec.name))?;

        if !found.col_type.eq_ignore_ascii_case(spec.col_type) {
            return Err(format!(
                "Column '{}.{}' has type '{}', expected '{}'",
                table, spec.name, found.col_type, spec.col_type
            ));
        }

        if found.not_null != spec.not_null {
            return Err(format!(
                "Column '{}.{}' not_null is {}, expected {}",
                table, spec.name, found.not_null, spec.not_null
            ));
        }

        if spec.forbid_default && found.dflt_value.is_some() {
            return Err(format!(
                "Column '{}.{}' unexpectedly has default value {:?}; expected NULL default",
                table, spec.name, found.dflt_value
            ));
        }
    }
    Ok(())
}

fn normalize_sql_fragment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = false;
    let mut in_single_quote = false;
    let mut in_double_quote = false;

    for ch in input.trim().chars() {
        if ch == '\'' && !in_double_quote {
            in_single_quote = !in_single_quote;
            out.push(ch);
            prev_space = false;
            continue;
        }
        if ch == '"' && !in_single_quote {
            in_double_quote = !in_double_quote;
            out.push(ch);
            prev_space = false;
            continue;
        }
        if !in_single_quote && !in_double_quote && ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(if !in_single_quote && !in_double_quote {
                ch.to_ascii_lowercase()
            } else {
                ch
            });
            prev_space = false;
        }
    }

    // Remove spaces immediately inside/around '(' and ')' and before ',' for canonical comparison
    let mut canonical = String::with_capacity(out.len());
    let chars: Vec<char> = out.chars().collect();
    in_single_quote = false;
    in_double_quote = false;
    for (i, &ch) in chars.iter().enumerate() {
        if ch == '\'' && !in_double_quote {
            in_single_quote = !in_single_quote;
            canonical.push(ch);
            continue;
        }
        if ch == '"' && !in_single_quote {
            in_double_quote = !in_double_quote;
            canonical.push(ch);
            continue;
        }
        if !in_single_quote && !in_double_quote && ch == ' ' {
            let prev = i.checked_sub(1).and_then(|idx| chars.get(idx)).copied();
            let next = chars.get(i + 1).copied();
            if matches!(prev, Some('(')) || matches!(next, Some('(' | ')' | ',')) {
                continue;
            }
        }
        canonical.push(ch);
    }
    canonical.trim().to_string()
}

/// Parses `(col_items, optional_where_clause)` from a SQLite `CREATE [UNIQUE] INDEX ... ON table(...) [WHERE ...]` SQL statement.
fn parse_create_index_sql(sql: &str) -> Option<(Vec<String>, Option<String>)> {
    // Find the first top-level '(' which starts the indexed column/expression list
    let mut in_single = false;
    let mut in_double = false;
    let mut open_idx = None;
    for (idx, ch) in sql.char_indices() {
        if ch == '\'' && !in_double {
            in_single = !in_single;
        } else if ch == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double && ch == '(' {
            open_idx = Some(idx);
            break;
        }
    }
    let open_pos = open_idx?;

    let mut depth = 0usize;
    let mut close_idx = None;
    in_single = false;
    in_double = false;
    for (offset, ch) in sql[open_pos..].char_indices() {
        if ch == '\'' && !in_double {
            in_single = !in_single;
        } else if ch == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
                if depth == 0 {
                    close_idx = Some(open_pos + offset);
                    break;
                }
            }
        }
    }
    let close_pos = close_idx?;

    let inside = &sql[open_pos + 1..close_pos];
    let mut items = Vec::new();
    let mut start = 0usize;
    depth = 0;
    in_single = false;
    in_double = false;
    for (idx, ch) in inside.char_indices() {
        if ch == '\'' && !in_double {
            in_single = !in_single;
        } else if ch == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            if ch == '(' {
                depth += 1;
            } else if ch == ')' && depth > 0 {
                depth -= 1;
            } else if ch == ',' && depth == 0 {
                items.push(inside[start..idx].trim().to_string());
                start = idx + 1;
            }
        }
    }
    items.push(inside[start..].trim().to_string());

    let after = sql[close_pos + 1..].trim();
    let where_clause = if after.len() >= 5 && after[..5].eq_ignore_ascii_case("where") {
        let rest = &after[5..];
        if rest.starts_with(char::is_whitespace) || rest.starts_with('(') {
            Some(rest.trim().to_string())
        } else {
            None
        }
    } else {
        None
    };

    Some((items, where_clause))
}

fn strip_index_item_modifiers(item: &str) -> String {
    let mut s = item.trim();
    // Strip trailing ASC / DESC
    loop {
        let trimmed = s.trim_end();
        if trimmed.len() >= 4
            && trimmed[trimmed.len() - 4..].eq_ignore_ascii_case("desc")
            && trimmed[..trimmed.len() - 4]
                .chars()
                .last()
                .map(|c| c.is_whitespace() || c == ')')
                .unwrap_or(false)
        {
            s = trimmed[..trimmed.len() - 4].trim_end();
            continue;
        }
        if trimmed.len() >= 3
            && trimmed[trimmed.len() - 3..].eq_ignore_ascii_case("asc")
            && trimmed[..trimmed.len() - 3]
                .chars()
                .last()
                .map(|c| c.is_whitespace() || c == ')')
                .unwrap_or(false)
        {
            s = trimmed[..trimmed.len() - 3].trim_end();
            continue;
        }
        // Strip trailing COLLATE <name>
        let lower = trimmed.to_ascii_lowercase();
        if let Some(pos) = lower.rfind("collate") {
            let before_ok = pos == 0
                || trimmed[..pos]
                    .chars()
                    .last()
                    .map(|c| c.is_whitespace() || c == ')')
                    .unwrap_or(false);
            let after = trimmed[pos + 7..].trim();
            if before_ok && !after.is_empty() && !after.contains(char::is_whitespace) {
                s = trimmed[..pos].trim_end();
                continue;
            }
        }
        break;
    }
    s.trim().to_string()
}

fn read_index_list(
    conn: &rusqlite::Connection,
    table: &str,
) -> std::result::Result<Vec<ActualIndexListEntry>, String> {
    let sql = format!("PRAGMA index_list(\"{}\")", table.replace('"', "\"\""));
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("Failed PRAGMA index_list for {}: {}", table, e))?;
    let rows = stmt
        .query_map([], |r| {
            let unique_int: i64 = r.get(2)?;
            let partial_int: i64 = r.get(4)?;
            Ok(ActualIndexListEntry {
                name: r.get(1)?,
                unique: unique_int != 0,
                partial: partial_int != 0,
            })
        })
        .map_err(|e| format!("Failed reading index_list for {}: {}", table, e))?;

    let mut entries = Vec::new();
    for r in rows {
        entries.push(r.map_err(|e| format!("Row error in index_list for {}: {}", table, e))?);
    }
    Ok(entries)
}

fn read_index_xinfo(
    conn: &rusqlite::Connection,
    index_name: &str,
) -> std::result::Result<Vec<ActualIndexXInfoEntry>, String> {
    let sql = format!(
        "PRAGMA index_xinfo(\"{}\")",
        index_name.replace('"', "\"\"")
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("Failed PRAGMA index_xinfo for {}: {}", index_name, e))?;
    let rows = stmt
        .query_map([], |r| {
            let desc_int: i64 = r.get(3)?;
            let key_int: i64 = r.get(5)?;
            Ok(ActualIndexXInfoEntry {
                cid: r.get(1)?,
                name: r.get(2)?,
                desc: desc_int != 0,
                coll: r.get(4)?,
                key: key_int != 0,
            })
        })
        .map_err(|e| format!("Failed reading index_xinfo for {}: {}", index_name, e))?;

    let mut cols = Vec::new();
    for r in rows {
        let entry = r.map_err(|e| format!("Row error in index_xinfo for {}: {}", index_name, e))?;
        if entry.key {
            cols.push(entry);
        }
    }
    Ok(cols)
}

fn check_single_index_entry(
    conn: &rusqlite::Connection,
    entry: &ActualIndexListEntry,
    index_sql: Option<&str>,
    spec: &IndexSpec,
) -> std::result::Result<(), String> {
    if entry.unique != spec.unique {
        return Err(format!(
            "Index '{}' unique={} does not match expected {}",
            entry.name, entry.unique, spec.unique
        ));
    }

    let expected_partial = spec.partial_where.is_some();
    if entry.partial != expected_partial {
        return Err(format!(
            "Index '{}' partial={} does not match expected {}",
            entry.name, entry.partial, expected_partial
        ));
    }

    let parsed_sql = index_sql.and_then(parse_create_index_sql);
    if let Some(expected_where) = spec.partial_where {
        let actual_where = parsed_sql
            .as_ref()
            .and_then(|(_, w)| w.as_deref())
            .ok_or_else(|| {
                format!(
                    "Index '{}' missing WHERE clause in sqlite_master SQL",
                    entry.name
                )
            })?;

        if normalize_sql_fragment(actual_where) != normalize_sql_fragment(expected_where) {
            return Err(format!(
                "Index '{}' partial WHERE '{}' does not match expected '{}'",
                entry.name, actual_where, expected_where
            ));
        }
    }

    let key_cols = read_index_xinfo(conn, &entry.name)?;
    if key_cols.len() != spec.columns.len() {
        return Err(format!(
            "Index '{}' has {} key columns, expected {}",
            entry.name,
            key_cols.len(),
            spec.columns.len()
        ));
    }

    for (idx, (actual, expected)) in key_cols.iter().zip(spec.columns.iter()).enumerate() {
        let actual_is_expr = actual.cid == -2;
        if actual_is_expr != expected.is_expression {
            return Err(format!(
                "Index '{}' column #{} is_expression={} does not match expected {}",
                entry.name, idx, actual_is_expr, expected.is_expression
            ));
        }

        if actual.desc != expected.desc {
            return Err(format!(
                "Index '{}' column #{} desc={} does not match expected {}",
                entry.name, idx, actual.desc, expected.desc
            ));
        }

        if !actual.coll.eq_ignore_ascii_case(expected.collation) {
            return Err(format!(
                "Index '{}' column #{} collation='{}' does not match expected '{}'",
                entry.name, idx, actual.coll, expected.collation
            ));
        }

        if expected.is_expression {
            let expr_item = parsed_sql
                .as_ref()
                .and_then(|(items, _)| items.get(idx))
                .ok_or_else(|| {
                    format!(
                        "Index '{}' missing expression SQL item #{}",
                        entry.name, idx
                    )
                })?;
            let actual_expr = strip_index_item_modifiers(expr_item);
            if normalize_sql_fragment(&actual_expr) != normalize_sql_fragment(expected.target) {
                return Err(format!(
                    "Index '{}' expression #{} '{}' does not match expected '{}'",
                    entry.name, idx, actual_expr, expected.target
                ));
            }
        } else {
            let actual_col = actual.name.as_deref().unwrap_or("");
            if !actual_col.eq_ignore_ascii_case(expected.target) {
                return Err(format!(
                    "Index '{}' column #{} is '{}', expected '{}'",
                    entry.name, idx, actual_col, expected.target
                ));
            }
        }
    }

    Ok(())
}

pub fn verify_index_spec(
    conn: &rusqlite::Connection,
    spec: &IndexSpec,
) -> std::result::Result<(), String> {
    let entries = read_index_list(conn, spec.table)?;

    if let Some(expected_name) = spec.name {
        // Verify exact table ownership via sqlite_master
        let master_info: Option<(String, Option<String>)> = conn
            .query_row(
                "SELECT tbl_name, sql FROM sqlite_master WHERE type = 'index' AND name = ?1",
                rusqlite::params![expected_name],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();

        let (actual_table, index_sql) = master_info.ok_or_else(|| {
            format!(
                "Missing index '{}' on table '{}'",
                expected_name, spec.table
            )
        })?;

        if !actual_table.eq_ignore_ascii_case(spec.table) {
            return Err(format!(
                "Index '{}' belongs to table '{}', expected '{}'",
                expected_name, actual_table, spec.table
            ));
        }

        let entry = entries
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(expected_name))
            .ok_or_else(|| {
                format!(
                    "Index '{}' not found in PRAGMA index_list('{}')",
                    expected_name, spec.table
                )
            })?;

        check_single_index_entry(conn, entry, index_sql.as_deref(), spec)
    } else {
        for entry in &entries {
            let index_sql: Option<String> = conn
                .query_row(
                    "SELECT sql FROM sqlite_master WHERE type = 'index' AND name = ?1",
                    rusqlite::params![entry.name],
                    |r| r.get(0),
                )
                .ok()
                .flatten();
            if check_single_index_entry(conn, entry, index_sql.as_deref(), spec).is_ok() {
                return Ok(());
            }
        }
        Err(format!(
            "No matching index on table '{}' satisfies constraint spec {:?}",
            spec.table, spec.columns
        ))
    }
}

fn verify_required_tables(conn: &rusqlite::Connection) -> std::result::Result<(), String> {
    for table in V0_REQUIRED_TABLES {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                rusqlite::params![table],
                |r| r.get(0),
            )
            .map_err(|e| format!("Failed querying sqlite_master for table {}: {}", table, e))?;
        if count == 0 {
            return Err(format!("Missing required table '{}'", table));
        }
    }
    Ok(())
}

pub fn verify_v0_schema(conn: &rusqlite::Connection) -> std::result::Result<(), String> {
    verify_required_tables(conn)?;
    verify_columns(conn, "tracks", V0_TRACK_COLUMNS)?;

    let cols = read_table_columns(conn, "tracks")?;
    let id_col = cols
        .iter()
        .find(|c| c.name == "id")
        .ok_or("Missing tracks.id")?;
    if id_col.pk != 1 {
        return Err("tracks.id must be PRIMARY KEY".to_string());
    }

    for v1_col in V1_NEW_TRACK_COLUMNS {
        if cols
            .iter()
            .any(|c| c.name.eq_ignore_ascii_case(v1_col.name))
        {
            return Err(format!(
                "V0 schema unexpectedly already contains V1 column '{}'",
                v1_col.name
            ));
        }
    }

    for idx_spec in V0_TRACK_INDEXES {
        verify_index_spec(conn, idx_spec)?;
    }
    Ok(())
}

pub fn verify_v1_schema(conn: &rusqlite::Connection) -> std::result::Result<(), String> {
    let version: i32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|e| format!("Failed reading user_version: {}", e))?;
    if version != CURRENT_SCHEMA_VERSION {
        return Err(format!(
            "Expected PRAGMA user_version={}, got {}",
            CURRENT_SCHEMA_VERSION, version
        ));
    }

    verify_required_tables(conn)?;
    verify_columns(conn, "tracks", V0_TRACK_COLUMNS)?;
    verify_columns(conn, "tracks", V1_NEW_TRACK_COLUMNS)?;

    let cols = read_table_columns(conn, "tracks")?;
    let id_col = cols
        .iter()
        .find(|c| c.name == "id")
        .ok_or("Missing tracks.id")?;
    if id_col.pk != 1 {
        return Err("tracks.id must be PRIMARY KEY".to_string());
    }

    for idx_spec in V0_TRACK_INDEXES {
        verify_index_spec(conn, idx_spec)?;
    }
    for idx_spec in V1_NEW_TRACK_INDEXES {
        verify_index_spec(conn, idx_spec)?;
    }
    Ok(())
}

pub fn initialize_and_migrate_with_hook<F>(
    conn: &mut rusqlite::Connection,
    before_commit_hook: F,
) -> std::result::Result<(), String>
where
    F: FnOnce(&rusqlite::Transaction<'_>) -> std::result::Result<(), String>,
{
    let tracks_exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'tracks'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("Failed checking tracks table existence: {}", e))?;

    let current_version: i32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|e| format!("Failed reading PRAGMA user_version: {}", e))?;

    if tracks_exists == 0 {
        if current_version != 0 {
            return Err(format!(
                "Corrupt database state: tracks table missing while PRAGMA user_version={}",
                current_version
            ));
        }
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|e| format!("Failed initializing base V0 schema: {}", e))?;
    }

    match current_version {
        0 => {
            verify_v0_schema(conn)?;

            let tx = conn
                .transaction()
                .map_err(|e| format!("Failed starting V1 migration transaction: {}", e))?;
            tx.execute_batch(V1_MIGRATION_SQL)
                .map_err(|e| format!("Failed applying V1 migration DDL: {}", e))?;
            tx.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)
                .map_err(|e| format!("Failed updating PRAGMA user_version=1: {}", e))?;

            before_commit_hook(&tx)?;

            tx.commit()
                .map_err(|e| format!("Failed committing V1 migration transaction: {}", e))?;

            verify_v1_schema(conn)?;
            Ok(())
        }
        1 => {
            verify_v1_schema(conn)?;
            Ok(())
        }
        other => Err(format!(
            "Unsupported database schema version: {} (expected <= {})",
            other, CURRENT_SCHEMA_VERSION
        )),
    }
}

pub fn initialize_and_migrate(conn: &mut rusqlite::Connection) -> std::result::Result<(), String> {
    initialize_and_migrate_with_hook(conn, |_| Ok(()))
}
