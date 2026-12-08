CREATE TABLE app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE connections (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    db_type TEXT NOT NULL,
    host TEXT NOT NULL,
    port INTEGER NOT NULL,
    username TEXT NOT NULL,
    database_name TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE sql_files (
    id TEXT PRIMARY KEY,
    filename TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    file_path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_sql_files_created ON sql_files (created_at);

CREATE TABLE execution_records (
    id TEXT PRIMARY KEY,
    sql_file_id TEXT,
    sql_filename TEXT NOT NULL,
    connection_id TEXT,
    connection_name TEXT NOT NULL,
    execution_status TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    started_at TEXT NOT NULL,
    finished_at TEXT NOT NULL,
    duration_ms INTEGER NOT NULL,
    affected_rows INTEGER,
    error_message TEXT,
    statement_index INTEGER,
    statements_total INTEGER NOT NULL,
    result_summary TEXT,
    FOREIGN KEY (sql_file_id) REFERENCES sql_files (id) ON DELETE SET NULL,
    FOREIGN KEY (connection_id) REFERENCES connections (id) ON DELETE SET NULL
);

CREATE INDEX idx_exec_file_conn_time ON execution_records (sql_file_id, connection_id, started_at);
CREATE INDEX idx_exec_started ON execution_records (started_at);

CREATE TABLE packages (
    id TEXT PRIMARY KEY,
    package_name TEXT NOT NULL,
    file_path TEXT NOT NULL,
    package_hash TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE package_items (
    id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    sql_file_id TEXT,
    sort_order INTEGER NOT NULL,
    content_hash TEXT NOT NULL,
    filename TEXT NOT NULL,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    FOREIGN KEY (package_id) REFERENCES packages (id) ON DELETE CASCADE,
    FOREIGN KEY (sql_file_id) REFERENCES sql_files (id) ON DELETE SET NULL,
    UNIQUE (package_id, sort_order)
);

CREATE INDEX idx_package_items_file ON package_items (sql_file_id);
CREATE INDEX idx_package_items_package ON package_items (package_id);
