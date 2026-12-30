CREATE TABLE IF NOT EXISTS ab_users (
    name VARCHAR(32) PRIMARY KEY,
    password_hash VARCHAR(255) NOT NULL,
    avatar VARCHAR(64) NOT NULL DEFAULT '',
    role VARCHAR(24) NOT NULL,
    disabled BIGINT NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS ab_sessions (
    digest CHAR(64) PRIMARY KEY,
    account VARCHAR(32) NOT NULL,
    expires BIGINT NOT NULL,
    FOREIGN KEY (account) REFERENCES ab_users(name) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS ab_posts (
    id CHAR(32) PRIMARY KEY,
    author VARCHAR(32) NOT NULL,
    head BIGINT NOT NULL,
    published BIGINT,
    published_at VARCHAR(32),
    blocked BIGINT NOT NULL DEFAULT 0,
    trashed BIGINT NOT NULL DEFAULT 0,
    reason VARCHAR(512) NOT NULL DEFAULT '',
    generation BIGINT NOT NULL DEFAULT 1,
    updated_at VARCHAR(32) NOT NULL,
    FOREIGN KEY (author) REFERENCES ab_users(name)
);

CREATE TABLE IF NOT EXISTS ab_versions (
    post_id CHAR(32) NOT NULL,
    revision BIGINT NOT NULL,
    title VARCHAR(160) NOT NULL,
    content TEXT NOT NULL,
    saved_by VARCHAR(32) NOT NULL,
    saved_at VARCHAR(32) NOT NULL,
    PRIMARY KEY (post_id, revision),
    FOREIGN KEY (post_id) REFERENCES ab_posts(id) ON DELETE CASCADE,
    FOREIGN KEY (saved_by) REFERENCES ab_users(name)
);

CREATE TABLE IF NOT EXISTS ab_settings (
    id BIGINT PRIMARY KEY,
    title VARCHAR(120) NOT NULL,
    registration BIGINT NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS ab_comments (
    id CHAR(32) PRIMARY KEY,
    post_id CHAR(32) NOT NULL,
    nickname VARCHAR(64) NOT NULL,
    account VARCHAR(32),
    avatar VARCHAR(64) NOT NULL,
    website VARCHAR(512) NOT NULL,
    message TEXT NOT NULL,
    ip VARCHAR(45) NOT NULL,
    status VARCHAR(16) NOT NULL,
    acted_by VARCHAR(32),
    acted_at VARCHAR(32),
    created_at VARCHAR(32) NOT NULL,
    FOREIGN KEY (post_id) REFERENCES ab_posts(id) ON DELETE CASCADE
);
