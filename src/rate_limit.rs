use std::{
    net::{IpAddr, SocketAddr},
    num::NonZeroU32,
    sync::Arc,
};

use axum::{
    extract::{ConnectInfo, Request, State},
    middleware::Next,
    response::Response,
};
use governor::{DefaultKeyedRateLimiter, Quota, clock::Clock};

use crate::error::{Error, Result};

const REQUESTS: NonZeroU32 = NonZeroU32::new(10).unwrap();

#[derive(Clone)]
pub struct RateLimiter {
    clients: Arc<DefaultKeyedRateLimiter<IpAddr>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            clients: Arc::new(DefaultKeyedRateLimiter::keyed(Quota::per_minute(REQUESTS))),
        }
    }
    fn check(&self, client: IpAddr) -> Result<()> {
        self.clients
            .check_key(&client)
            .map_err(|denied| Error::TooManyRequests {
                retry_after: denied.wait_time_from(self.clients.clock().now()),
            })?;
        self.clients.retain_recent();
        Ok(())
    }
}

pub async fn limit(
    State(limiter): State<RateLimiter>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Result<Response> {
    limiter.check(client.ip())?;
    Ok(next.run(request).await)
}
