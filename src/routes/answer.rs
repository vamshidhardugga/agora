use axum::{
    Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};

use crate::{
    error::Result,
    extract::{Json, Path, Query},
    store::Store,
    types::{
        account::Session,
        answer::{Answer, NewAnswer},
        pagination::Pagination,
        question::QuestionId,
    },
};

pub fn router() -> Router<Store> {
    Router::new()
        .route("/answers", post(create))
        .route("/questions/{id}/answers", get(list))
}

async fn list(
    State(store): State<Store>,
    Path(question_id): Path<QuestionId>,
    Query(pagination): Query<Pagination>,
) -> Result<Json<Vec<Answer>>> {
    store.answers(question_id, pagination).await.map(Json)
}

async fn create(
    State(store): State<Store>,
    session: Session,
    Json(answer): Json<NewAnswer>,
) -> Result<(StatusCode, Json<Answer>)> {
    let answer = store.create_answer(answer, session.account_id).await?;
    Ok((StatusCode::CREATED, Json(answer)))
}
