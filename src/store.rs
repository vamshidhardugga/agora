use sqlx::postgres::PgPool;

use crate::{
    error::{Error, Result},
    types::{
        account::{Account, AccountId, Session},
        answer::{Answer, NewAnswer},
        pagination::Pagination,
        question::{NewQuestion, Question, QuestionId},
    },
};

#[derive(Clone)]
pub struct Store {
    pool: PgPool,
}

impl Store {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }
    pub async fn questions(&self, pagination: Pagination) -> Result<Vec<Question>> {
        let questions = sqlx::query_as!(
            Question,
            r#"SELECT id AS "id: _", title, content, tags FROM questions ORDER BY id LIMIT $1 OFFSET $2"#,
            pagination.limit(),
            pagination.offset(),
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(questions)
    }
    pub async fn create_question(&self, question: NewQuestion, account_id: AccountId) -> Result<Question> {
        let question = sqlx::query_as!(
            Question,
            r#"INSERT INTO questions (title, content, tags, account_id)
               VALUES ($1, $2, $3, $4)
               RETURNING id AS "id: _", title, content, tags"#,
            question.title,
            question.content,
            question.tags.as_deref(),
            account_id as AccountId,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(question)
    }
    pub async fn update_question(
        &self,
        id: QuestionId,
        question: NewQuestion,
        account_id: AccountId,
    ) -> Result<Question> {
        let updated = sqlx::query_as!(
            Question,
            r#"UPDATE questions SET title = $1, content = $2, tags = $3
               WHERE id = $4 AND account_id = $5
               RETURNING id AS "id: _", title, content, tags"#,
            question.title,
            question.content,
            question.tags.as_deref(),
            id as QuestionId,
            account_id as AccountId,
        )
        .fetch_optional(&self.pool)
        .await?;
        match updated {
            Some(question) => Ok(question),
            None => Err(self.why_not_changed(id).await),
        }
    }
    pub async fn delete_question(&self, id: QuestionId, account_id: AccountId) -> Result<()> {
        let deleted = sqlx::query!(
            "DELETE FROM questions WHERE id = $1 AND account_id = $2",
            id as QuestionId,
            account_id as AccountId,
        )
        .execute(&self.pool)
        .await?;
        match deleted.rows_affected() {
            0 => Err(self.why_not_changed(id).await),
            _ => Ok(()),
        }
    }
    async fn why_not_changed(&self, id: QuestionId) -> Error {
        match self.question_exists(id).await {
            Ok(true) => Error::Forbidden,
            Ok(false) => Error::QuestionNotFound,
            Err(err) => err,
        }
    }
    async fn question_exists(&self, id: QuestionId) -> Result<bool> {
        let exists = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM questions WHERE id = $1) AS "exists!""#,
            id as QuestionId,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(exists)
    }
    pub async fn answers(&self, question_id: QuestionId, pagination: Pagination) -> Result<Vec<Answer>> {
        let answers = sqlx::query_as!(
            Answer,
            r#"SELECT id AS "id: _", content, question_id AS "question_id: _" FROM answers
               WHERE question_id = $1 ORDER BY id LIMIT $2 OFFSET $3"#,
            question_id as QuestionId,
            pagination.limit(),
            pagination.offset(),
        )
        .fetch_all(&self.pool)
        .await?;
        if answers.is_empty() && !self.question_exists(question_id).await? {
            return Err(Error::QuestionNotFound);
        }
        Ok(answers)
    }
    pub async fn create_answer(&self, answer: NewAnswer, account_id: AccountId) -> Result<Answer> {
        let answer = sqlx::query_as!(
            Answer,
            r#"INSERT INTO answers (content, question_id, account_id)
               VALUES ($1, $2, $3)
               RETURNING id AS "id: _", content, question_id AS "question_id: _""#,
            answer.content,
            answer.question_id as QuestionId,
            account_id as AccountId,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(answer)
    }
    pub async fn create_account(&self, email: &str, password_hash: &str) -> Result<()> {
        sqlx::query!(
            "INSERT INTO accounts (email, password_hash) VALUES ($1, $2)",
            email,
            password_hash,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    pub async fn find_account(&self, email: &str) -> Result<Option<Account>> {
        let account = sqlx::query_as!(
            Account,
            r#"SELECT id AS "id: _", password_hash FROM accounts WHERE email = $1"#,
            email,
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(account)
    }
    pub async fn create_session(&self, token: &str, account_id: AccountId) -> Result<()> {
        sqlx::query!(
            "WITH expired AS (DELETE FROM sessions WHERE expires_on <= NOW())
             INSERT INTO sessions (token_hash, account_id) VALUES (sha256($1), $2)",
            token.as_bytes(),
            account_id as AccountId,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    pub async fn find_session(&self, token: &str) -> Result<Option<Session>> {
        let session = sqlx::query_as!(
            Session,
            r#"SELECT account_id AS "account_id: _" FROM sessions WHERE token_hash = sha256($1) AND expires_on > NOW()"#,
            token.as_bytes(),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(session)
    }
}
