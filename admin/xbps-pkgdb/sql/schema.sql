-- xbps package database schema
CREATE TABLE IF NOT EXISTS packages (
    pkgname TEXT NOT NULL PRIMARY KEY,
    version TEXT NOT NULL,
    revision TEXT NOT NULL,
    arch TEXT NOT NULL,
    build_date INTEGER NOT NULL,
    install_date INTEGER NOT NULL,
    maintainer TEXT,
    short_desc TEXT,
    long_desc TEXT,
    homepage TEXT,
    license TEXT,
    provides TEXT,
    requires TEXT,
    conflicts TEXT,
    replaces TEXT,
    suggests TEXT,
    run_depends TEXT,
    build_depends TEXT,
    test_depends TEXT,
    preserve TEXT,
    conffiles TEXT,
    files TEXT,
    symlinks TEXT,
    directories TEXT,
    state TEXT NOT NULL DEFAULT 'installed',
    auto_installed INTEGER NOT NULL DEFAULT 0,
    repo TEXT,
    pkgver TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_packages_repo ON packages(repo);
CREATE INDEX IF NOT EXISTS idx_packages_state ON packages(state);
CREATE INDEX IF NOT EXISTS idx_packages_auto_installed ON packages(auto_installed);

CREATE TABLE IF NOT EXISTS repositories (
    name TEXT NOT NULL PRIMARY KEY,
    url TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    priority INTEGER NOT NULL DEFAULT 0,
    signedby TEXT,
    pubkey TEXT
);

CREATE TABLE IF NOT EXISTS configuration (
    key TEXT NOT NULL PRIMARY KEY,
    value TEXT
);

-- Insert default configuration
INSERT OR IGNORE INTO configuration (key, value) VALUES 
    ('db_version', '1'),
    ('created_at', datetime('now'));