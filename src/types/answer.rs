use serde::{Deserialize, Serialize};
use sqlx::Type;

use crate::types::question::QuestionId;

#[derive(Serialize, Type, Debug, Clone, Copy, PartialEq, Eq)]
#[sqlx(transparent)]
pub struct AnswerId(i32);

#[derive(Serialize)]
pub struct Answer {
    pub id: AnswerId,
    pub content: String,
    pub question_id: QuestionId,
}

#[derive(Deserialize)]
pub struct NewAnswer {
    pub content: String,
    pub question_id: QuestionId,
}
