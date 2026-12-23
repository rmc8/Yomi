pub const SCHEMA_SQL: &str = r"
CREATE TABLE IF NOT EXISTS accounts (
    did TEXT PRIMARY KEY,
    handle TEXT NOT NULL,
    pds_url TEXT NOT NULL,
    auth_type TEXT NOT NULL,
    display_name TEXT,
    avatar_url TEXT,
    is_active INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS publications (
    uri TEXT PRIMARY KEY,
    author_did TEXT NOT NULL,
    url TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    icon_url TEXT,
    show_in_discover INTEGER,
    is_subscribed INTEGER NOT NULL DEFAULT 0,
    is_verified INTEGER NOT NULL DEFAULT 0,
    synced_at TEXT
);

CREATE TABLE IF NOT EXISTS documents (
    uri TEXT PRIMARY KEY,
    cid TEXT,
    author_did TEXT NOT NULL,
    author_handle TEXT,
    site_ref TEXT NOT NULL,
    source_domain TEXT,
    title TEXT NOT NULL,
    path TEXT,
    canonical_url TEXT,
    description TEXT,
    content_type TEXT,
    content_json TEXT,
    text_content TEXT,
    extracted_html TEXT,
    cover_image_url TEXT,
    published_at TEXT NOT NULL,
    lang TEXT,
    labels_json TEXT,
    tags_json TEXT,
    bsky_post_uri TEXT,
    is_read INTEGER NOT NULL DEFAULT 0,
    is_bookmarked INTEGER NOT NULL DEFAULT 0,
    bookmarked_at TEXT,
    scroll_position REAL NOT NULL DEFAULT 0.0,
    synced_at TEXT NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS documents_fts USING fts5(
    uri UNINDEXED,
    title,
    description,
    text_content,
    tags_json,
    tokenize = 'trigram'
);

CREATE TABLE IF NOT EXISTS drafts (
    id TEXT PRIMARY KEY,
    account_did TEXT NOT NULL,
    target_site_ref TEXT,
    remote_uri TEXT,
    title TEXT NOT NULL DEFAULT '',
    slug TEXT,
    body_markdown TEXT NOT NULL DEFAULT '',
    tags_json TEXT,
    labels_json TEXT,
    description TEXT,
    cover_image_path TEXT,
    cover_image_json TEXT,
    scheduled_at TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS draft_versions (
    id TEXT PRIMARY KEY,
    draft_id TEXT NOT NULL,
    title TEXT NOT NULL,
    slug TEXT,
    body_markdown TEXT NOT NULL,
    tags_json TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS muted_actors (
    did TEXT PRIMARY KEY,
    handle TEXT,
    muted_at TEXT NOT NULL,
    source TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_documents_published_at ON documents (published_at DESC);
CREATE INDEX IF NOT EXISTS idx_documents_lang ON documents (lang);
CREATE INDEX IF NOT EXISTS idx_documents_is_read ON documents (is_read);
CREATE INDEX IF NOT EXISTS idx_documents_is_bookmarked ON documents (is_bookmarked);
CREATE INDEX IF NOT EXISTS idx_draft_versions_draft ON draft_versions (draft_id, created_at DESC);
";
