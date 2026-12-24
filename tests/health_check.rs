use agora::router;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use sqlx::PgPool;
use tower::ServiceExt;

#[tokio::test]
async fn health_check() {
    let pool = PgPool::connect_lazy("postgres://unused").expect("failed to create pool");
    let response = router(pool)
        .oneshot(
            Request::get("/health")
                .body(Body::empty())
                .expect("failed to build request"),
        )
        .await
        .expect("failed to call router");
    assert_eq!(response.status(), StatusCode::OK);
}
