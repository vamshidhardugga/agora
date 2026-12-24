CREATE TABLE questions (
    id SERIAL PRIMARY KEY,
    title VARCHAR(255) NOT NULL,
    content TEXT NOT NULL,
    tags TEXT[],
    created_on TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    account_id INTEGER NOT NULL REFERENCES accounts
);

-- Postgres does not index foreign keys by itself. Without an index, deleting an account scans the whole table.
CREATE INDEX questions_account_id ON questions (account_id);
