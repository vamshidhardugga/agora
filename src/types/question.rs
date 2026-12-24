use serde::{Deserialize, Serialize};
use sqlx::Type;

#[derive(Deserialize, Serialize, Type, Debug, Clone, Copy, PartialEq, Eq)]
#[sqlx(transparent)]
pub struct QuestionId(i32);

#[derive(Serialize)]
pub struct Question {
    pub id: QuestionId,
    pub title: String,
    pub content: String,
    pub tags: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct NewQuestion {
    pub title: String,
    pub content: String,
    pub tags: Option<Vec<String>>,
}
