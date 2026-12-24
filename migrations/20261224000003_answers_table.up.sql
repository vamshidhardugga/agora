CREATE TABLE answers (
    id SERIAL PRIMARY KEY,
    content TEXT NOT NULL,
    created_on TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    question_id INTEGER NOT NULL REFERENCES questions ON DELETE CASCADE,
    account_id INTEGER NOT NULL REFERENCES accounts
);

-- Keep deleting a question or an account fast.
CREATE INDEX answers_question_id ON answers (question_id);
CREATE INDEX answers_account_id ON answers (account_id);
