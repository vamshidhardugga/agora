CREATE TABLE sessions (
    token_hash BYTEA PRIMARY KEY,
    account_id INTEGER NOT NULL REFERENCES accounts ON DELETE CASCADE,
    expires_on TIMESTAMPTZ NOT NULL DEFAULT NOW() + INTERVAL '1 day'
);

-- Keeps deleting an account fast.
CREATE INDEX sessions_account_id ON sessions (account_id);
-- Used to remove expired sessions at every login.
CREATE INDEX sessions_expires_on ON sessions (expires_on);
