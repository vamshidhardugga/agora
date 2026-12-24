use axum::{
    Router,
    extract::State,
    http::StatusCode,
    routing::{get, put},
};

use crate::{
    error::Result,
    extract::{Json, Path, Query},
    store::Store,
    types::{
        account::Session,
        pagination::Pagination,
        question::{NewQuestion, Question, QuestionId},
    },
};

pub fn router() -> Router<Store> {
    Router::new()
        .route("/questions", get(list).post(create))
        .route("/questions/{id}", put(update).delete(delete))
}

async fn list(State(store): State<Store>, Query(pagination): Query<Pagination>) -> Result<Json<Vec<Question>>> {
    store.questions(pagination).await.map(Json)
}

async fn create(
    State(store): State<Store>,
    session: Session,
    Json(question): Json<NewQuestion>,
) -> Result<(StatusCode, Json<Question>)> {
    let question = store.create_question(question, session.account_id).await?;
    Ok((StatusCode::CREATED, Json(question)))
}

async fn update(
    State(store): State<Store>,
    session: Session,
    Path(id): Path<QuestionId>,
    Json(question): Json<NewQuestion>,
) -> Result<Json<Question>> {
    store.update_question(id, question, session.account_id).await.map(Json)
}

async fn delete(State(store): State<Store>, session: Session, Path(id): Path<QuestionId>) -> Result<StatusCode> {
    store.delete_question(id, session.account_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
