mod answer;
mod authentication;
mod question;

use axum::{Router, extract::State, http::StatusCode, routing::get};

use crate::{
    error::{Error, Result},
    store::Store,
};

pub fn router() -> Router<Store> {
    Router::new()
        .route("/health", get(|| async { StatusCode::OK }))
        .route("/ready", get(ready))
        .merge(answer::router())
        .merge(authentication::router())
        .merge(question::router())
        .fallback(|| async { Error::RouteNotFound })
        .method_not_allowed_fallback(|| async { Error::MethodNotAllowed })
}

async fn ready(State(store): State<Store>) -> Result<StatusCode> {
    store.ping().await?;
    Ok(StatusCode::OK)
}
