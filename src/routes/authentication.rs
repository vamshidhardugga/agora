use std::sync::LazyLock;

use axum::{
    Router,
    extract::{FromRequestParts, State},
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
    middleware,
    routing::post,
};
use tokio::{sync::Semaphore, task::spawn_blocking};

use crate::{
    error::{Error, Result},
    extract::Json,
    rate_limit::{self, RateLimiter},
    store::Store,
    types::account::{Credentials, Session},
};

/// Limits how many passwords are hashed at the same time. Each one takes 19 MiB of memory and a full CPU core, so
/// without a limit a burst of logins could bring the service down.
static HASHING: Semaphore = Semaphore::const_new(4);

/// Verified when an account does not exist, so that the response time does not reveal which accounts do.
static UNKNOWN_ACCOUNT_HASH: LazyLock<String> =
    LazyLock::new(|| hash_password(&generate_token()).expect("default settings are valid"));

/// Both routes share one limit per client, which slows down password guessing.
pub fn router() -> Router<Store> {
    Router::new()
        .route("/registration", post(register))
        .route("/login", post(login))
        .route_layer(middleware::from_fn_with_state(RateLimiter::new(), rate_limit::limit))
}

async fn register(
    State(store): State<Store>,
    Json(credentials): Json<Credentials>,
) -> Result<(StatusCode, Json<&'static str>)> {
    credentials.validate()?;
    let email = credentials.email();
    let password_hash = run_hashing(move || hash_password(&credentials.password)).await?;
    store.create_account(&email, &password_hash).await?;
    Ok((StatusCode::CREATED, Json("Account added")))
}

/// Returns a new token, which is valid for one day.
async fn login(State(store): State<Store>, Json(credentials): Json<Credentials>) -> Result<Json<String>> {
    let account = store.find_account(&credentials.email()).await?;
    let account_id = run_hashing(move || {
        let hash = account
            .as_ref()
            .map_or(UNKNOWN_ACCOUNT_HASH.as_str(), |account| &account.password_hash);
        let verified = argon2::verify_encoded(hash, credentials.password.as_bytes())?;
        account
            .filter(|_| verified)
            .map(|account| account.id)
            .ok_or(Error::WrongPassword)
    })
    .await?;

    let token = generate_token();
    store.create_session(&token, account_id).await?;
    Ok(Json(token))
}

/// Route handlers that take a [`Session`] are only reachable with a valid token.
impl FromRequestParts<Store> for Session {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, store: &Store) -> Result<Self> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or(Error::Unauthenticated)?;
        store
            .find_session(token.strip_prefix("Bearer ").unwrap_or(token))
            .await?
            .ok_or(Error::Unauthenticated)
    }
}

/// Runs password hashing on a separate thread. It is slow on purpose, and would block other requests.
async fn run_hashing<T, F>(hashing: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    let permit = HASHING.acquire().await.expect("semaphore is never closed");
    spawn_blocking(move || {
        // Released when the work is done, even if the client is gone by then.
        let _permit = permit;
        hashing()
    })
    .await?
}

fn hash_password(password: &str) -> Result<String> {
    let salt = rand::random::<[u8; 32]>();
    Ok(argon2::hash_encoded(
        password.as_bytes(),
        &salt,
        &argon2::Config::default(),
    )?)
}

/// 256 random bits as hexadecimal text.
fn generate_token() -> String {
    format!("{:032x}{:032x}", rand::random::<u128>(), rand::random::<u128>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash() {
        let hash = hash_password("password").unwrap();
        assert!(argon2::verify_encoded(&hash, b"password").unwrap());
        assert!(!argon2::verify_encoded(&hash, b"wrong").unwrap());
    }

    #[test]
    fn tokens_are_unique() {
        let token = generate_token();
        assert_eq!(token.len(), 64);
        assert_ne!(token, generate_token());
    }
}
