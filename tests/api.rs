use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use agora::router;
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{ConnectInfo, connect_info::MockConnectInfo},
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const JSON: &str = "application/json";
const CLIENT: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1);

struct App {
    router: Router,
    pool: PgPool,
}

impl App {
    fn new(pool: PgPool) -> App {
        App {
            router: router(pool.clone()).layer(MockConnectInfo(CLIENT)),
            pool,
        }
    }
    async fn send(&self, request: Request<Body>) -> (StatusCode, String) {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }
    async fn call(&self, method: Method, uri: &str, token: &str, body: Value) -> (StatusCode, String) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::AUTHORIZATION, token)
            .header(header::CONTENT_TYPE, JSON)
            .body(Body::from(body.to_string()))
            .unwrap();
        self.send(request).await
    }
    async fn get(&self, uri: &str) -> (StatusCode, String) {
        self.send(Request::get(uri).body(Body::empty()).unwrap()).await
    }
    async fn sign_up(&self, email: &str) -> String {
        let credentials = json!({ "email": email, "password": "password" });
        let (status, body) = self.call(Method::POST, "/registration", "", credentials.clone()).await;
        assert_eq!((status, body.as_str()), (StatusCode::CREATED, "\"Account added\""));
        let (status, body) = self.call(Method::POST, "/login", "", credentials).await;
        assert_eq!(status, StatusCode::OK);
        serde_json::from_str(&body).unwrap()
    }
    async fn add_question(&self, token: &str, title: &str) -> Value {
        let question = json!({ "title": title, "content": "How can I test?", "tags": ["faq"] });
        let (status, body) = self.call(Method::POST, "/questions", token, question).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_str(&body).unwrap()
    }
}

fn error(message: &str) -> String {
    json!({ "error": message }).to_string()
}

#[sqlx::test]
async fn registration_and_login(pool: PgPool) {
    let app = App::new(pool);
    app.sign_up("test@email.com").await;
    let duplicate = json!({ "email": "test@email.com", "password": "other-password" });
    let (status, body) = app.call(Method::POST, "/registration", "", duplicate.clone()).await;
    assert_eq!((status, body), (StatusCode::CONFLICT, error("Account already exists")));
    let wrong_password = app.call(Method::POST, "/login", "", duplicate).await;
    let unknown = json!({ "email": "nobody@email.com", "password": "other-password" });
    let unknown_account = app.call(Method::POST, "/login", "", unknown).await;
    assert_eq!(wrong_password.0, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_password, unknown_account);
}

#[sqlx::test]
async fn password_is_stored_hashed(pool: PgPool) {
    let app = App::new(pool);
    app.sign_up("test@email.com").await;
    let stored: String = sqlx::query_scalar("SELECT password_hash FROM accounts")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(stored.starts_with("$argon2id$"), "{stored}");
}

#[sqlx::test]
async fn changes_need_a_valid_token(pool: PgPool) {
    let app = App::new(pool);
    let question = json!({ "title": "title", "content": "content" });
    for (method, uri) in [
        (Method::POST, "/questions"),
        (Method::PUT, "/questions/1"),
        (Method::DELETE, "/questions/1"),
        (Method::POST, "/answers"),
    ] {
        let (status, _) = app.call(method.clone(), uri, "wrong", question.clone()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        let request = Request::builder().method(method.clone()).uri(uri);
        let (status, _) = app.send(request.body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri} without token");
    }
}

#[sqlx::test]
async fn token_expires_after_one_day(pool: PgPool) {
    let app = App::new(pool);
    let token = app.sign_up("test@email.com").await;
    let question = json!({ "title": "title", "content": "content" });
    let age = "UPDATE sessions SET expires_on = expires_on - $1::text::interval";
    sqlx::query(age).bind("23 hours").execute(&app.pool).await.unwrap();
    let (status, _) = app.call(Method::POST, "/questions", &token, question.clone()).await;
    assert_eq!(status, StatusCode::CREATED);
    sqlx::query(age).bind("1 hour").execute(&app.pool).await.unwrap();
    let (status, _) = app.call(Method::POST, "/questions", &token, question).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let credentials = json!({ "email": "test@email.com", "password": "password" });
    app.call(Method::POST, "/login", "", credentials).await;
    let sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(sessions, 1);
}

#[sqlx::test]
async fn token_is_stored_hashed(pool: PgPool) {
    let app = App::new(pool);
    let token = app.sign_up("test@email.com").await;
    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM sessions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(stored.len(), 32);
    assert_ne!(stored, token.as_bytes());
}

#[sqlx::test]
async fn question_lifecycle(pool: PgPool) {
    let app = App::new(pool);
    let token = app.sign_up("test@email.com").await;
    let question = app.add_question(&token, "First question").await;
    let expected = json!({ "id": 1, "title": "First question", "content": "How can I test?", "tags": ["faq"] });
    assert_eq!(question, expected);
    let update = json!({ "id": 1, "title": "New title", "content": "New content" });
    let bearer = format!("Bearer {token}");
    let (status, body) = app.call(Method::PUT, "/questions/1", &bearer, update).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let expected = json!([{ "id": 1, "title": "New title", "content": "New content", "tags": null }]);
    let (_, body) = app.get("/questions").await;
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), expected);
    let (status, body) = app.call(Method::DELETE, "/questions/1", &token, json!({})).await;
    assert_eq!((status, body.as_str()), (StatusCode::NO_CONTENT, ""));
    assert_eq!(app.get("/questions").await, (StatusCode::OK, "[]".to_string()));
}

#[sqlx::test]
async fn only_the_owner_can_change_a_question(pool: PgPool) {
    let app = App::new(pool);
    let owner = app.sign_up("owner@email.com").await;
    let other = app.sign_up("other@email.com").await;
    app.add_question(&owner, "Mine").await;
    let update = json!({ "title": "Stolen", "content": "Stolen" });
    let (status, _) = app.call(Method::PUT, "/questions/1", &other, update).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = app.call(Method::DELETE, "/questions/1", &other, json!({})).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, body) = app.get("/questions").await;
    let questions: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(questions[0]["title"], "Mine");
}

#[sqlx::test]
async fn pagination(pool: PgPool) {
    let app = App::new(pool);
    let token = app.sign_up("test@email.com").await;
    for title in ["one", "two", "three"] {
        app.add_question(&token, title).await;
    }
    let (status, body) = app.get("/questions?limit=1&offset=1").await;
    assert_eq!(status, StatusCode::OK);
    let questions: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(questions.as_array().unwrap().len(), 1);
    assert_eq!(questions[0]["title"], "two");
    let count = async |uri: &str| {
        let (status, body) = app.get(uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        serde_json::from_str::<Vec<Value>>(&body).unwrap().len()
    };
    assert_eq!(count("/questions?limit=2").await, 2);
    assert_eq!(count("/questions?offset=1").await, 2);
    sqlx::query(
        "INSERT INTO questions (title, content, account_id)
         SELECT 'title', 'content', accounts.id FROM accounts, generate_series(1, 200)",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(count("/questions").await, 100);
    assert_eq!(count("/questions?limit=4000000000").await, 100);
    for uri in ["/questions?limit=-1", "/questions?limit=x", "/questions?offset=-1"] {
        assert_eq!(app.get(uri).await.0, StatusCode::BAD_REQUEST, "{uri}");
    }
}

#[sqlx::test]
async fn answers(pool: PgPool) {
    let app = App::new(pool);
    let token = app.sign_up("test@email.com").await;
    app.add_question(&token, "First question").await;
    let answer = json!({ "question_id": 1, "content": "an answer" });
    let (status, body) = app.call(Method::POST, "/answers", &token, answer).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let expected = json!({ "id": 1, "question_id": 1, "content": "an answer" });
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), expected);
    let content: String = sqlx::query_scalar("SELECT content FROM answers")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(content, "an answer");
    let answer = json!({ "question_id": 99, "content": "answer" });
    let (status, body) = app.call(Method::POST, "/answers", &token, answer).await;
    assert_eq!((status, body), (StatusCode::NOT_FOUND, error("Question not found")));
    let (status, _) = app.call(Method::DELETE, "/questions/1", &token, json!({})).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let answers: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM answers")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(answers, 0);
}

#[sqlx::test]
async fn list_answers(pool: PgPool) {
    let app = App::new(pool);
    let token = app.sign_up("test@email.com").await;
    for title in ["answered", "unanswered"] {
        app.add_question(&token, title).await;
    }
    for content in ["one", "two", "three"] {
        let answer = json!({ "question_id": 1, "content": content });
        let (status, _) = app.call(Method::POST, "/answers", &token, answer).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let list = async |uri: &str| {
        let (status, body) = app.get(uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        serde_json::from_str::<Value>(&body).unwrap()
    };
    let one = json!({ "id": 1, "question_id": 1, "content": "one" });
    let two = json!({ "id": 2, "question_id": 1, "content": "two" });
    let three = json!({ "id": 3, "question_id": 1, "content": "three" });
    assert_eq!(list("/questions/1/answers").await, json!([one, two, three]));
    assert_eq!(list("/questions/1/answers?limit=1&offset=1").await, json!([two]));
    assert_eq!(list("/questions/1/answers?offset=3").await, json!([]));
    assert_eq!(list("/questions/2/answers").await, json!([]));
    let not_found = (StatusCode::NOT_FOUND, error("Question not found"));
    assert_eq!(app.get("/questions/99/answers").await, not_found);
}

#[sqlx::test]
async fn unknown_question(pool: PgPool) {
    let app = App::new(pool);
    let token = app.sign_up("test@email.com").await;
    let question = json!({ "title": "title", "content": "content" });
    for method in [Method::PUT, Method::DELETE] {
        let (status, _) = app.call(method, "/questions/99", &token, question.clone()).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}

#[sqlx::test]
async fn invalid_input(pool: PgPool) {
    let app = App::new(pool);
    let token = app.sign_up("test@email.com").await;
    for (email, password) in [("test", "password"), ("other@email.com", "short")] {
        let credentials = json!({ "email": email, "password": password });
        let (status, _) = app.call(Method::POST, "/registration", "", credentials).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{email}");
    }
    let credentials = json!({ "email": "Test@Email.com", "password": "password" });
    let (status, _) = app.call(Method::POST, "/registration", "", credentials.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = app.call(Method::POST, "/login", "", credentials).await;
    assert_eq!(status, StatusCode::OK);
    let long_title = json!({ "title": "x".repeat(256), "content": "content" });
    let (status, _) = app.call(Method::POST, "/questions", &token, long_title).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let long_content = json!({ "title": "title", "content": "x".repeat(65 * 1024) });
    let (status, _) = app.call(Method::POST, "/questions", &token, long_content).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[sqlx::test]
async fn database_outage(pool: PgPool) {
    let app = App::new(pool);
    assert_eq!(app.get("/ready").await.0, StatusCode::OK);
    app.pool.close().await;
    let unavailable = (StatusCode::SERVICE_UNAVAILABLE, error("Service Unavailable"));
    assert_eq!(app.get("/ready").await, unavailable);
    assert_eq!(app.get("/questions").await, unavailable);
    assert_eq!(app.get("/health").await.0, StatusCode::OK);
}

#[sqlx::test]
async fn unknown_route(pool: PgPool) {
    let app = App::new(pool);
    assert_eq!(
        app.get("/nothing").await,
        (StatusCode::NOT_FOUND, error("Route not found"))
    );
}

#[sqlx::test]
async fn unreadable_requests(pool: PgPool) {
    let app = App::new(pool);
    let token = app.sign_up("test@email.com").await;
    for (method, uri, content_type, body, expected) in [
        (Method::PATCH, "/questions", None, "", StatusCode::METHOD_NOT_ALLOWED),
        (Method::GET, "/questions?limit=x", None, "", StatusCode::BAD_REQUEST),
        (Method::DELETE, "/questions/x", None, "", StatusCode::BAD_REQUEST),
        (
            Method::POST,
            "/questions",
            None,
            "{}",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        (Method::POST, "/questions", Some(JSON), "{", StatusCode::BAD_REQUEST),
        (
            Method::POST,
            "/questions",
            Some(JSON),
            "{}",
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ] {
        let mut request = Request::builder()
            .method(method.clone())
            .uri(uri)
            .header(header::AUTHORIZATION, &token);
        if let Some(content_type) = content_type {
            request = request.header(header::CONTENT_TYPE, content_type);
        }
        let (status, body) = app.send(request.body(Body::from(body)).unwrap()).await;
        assert_eq!(status, expected, "{method} {uri} {body}");
        let body: Value = serde_json::from_str(&body).unwrap();
        assert!(body["error"].is_string(), "{method} {uri} {body}");
    }
}

#[sqlx::test]
async fn logins_are_limited_per_client(pool: PgPool) {
    let app = App::new(pool);
    let login = async |client: [u8; 4]| {
        let mut request = Request::post("/login").body(Body::empty()).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from((client, 1))));
        app.router.clone().oneshot(request).await.unwrap()
    };
    for _ in 0..10 {
        assert_eq!(login([10, 0, 0, 1]).await.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let response = login([10, 0, 0, 1]).await;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    let retry_after = response.headers()[header::RETRY_AFTER].to_str().unwrap();
    assert!((1..=6).contains(&retry_after.parse().unwrap()), "{retry_after}");
    assert_eq!(login([10, 0, 0, 2]).await.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(app.get("/questions").await.0, StatusCode::OK);
}
