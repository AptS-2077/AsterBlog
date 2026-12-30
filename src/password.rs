use crate::http::{Error, Result, internal, invalid};
use aster_forge_crypto::{hash_password, verify_password};
use axum::http::StatusCode;
use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::Semaphore;

const SLOW_DOWN: Error = Error(StatusCode::TOO_MANY_REQUESTS, "请求过于频繁，请稍后再试");

pub struct Guard {
    slots: Arc<Semaphore>,
    attempts: Mutex<HashMap<IpAddr, (Instant, u32)>>,
}

impl Guard {
    pub fn new() -> Self {
        Self {
            slots: Arc::new(Semaphore::new(2)),
            attempts: Mutex::default(),
        }
    }

    // Peer addresses only. Never trust a client-controlled X-Forwarded-For.
    pub fn check(&self, ip: IpAddr) -> Result<()> {
        let mut records = self.attempts.lock().map_err(internal)?;
        records.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(60));
        if records.len() >= 8192 && !records.contains_key(&ip) {
            return Err(SLOW_DOWN);
        }
        let (_, count) = records.entry(ip).or_insert_with(|| (Instant::now(), 0));
        if *count >= 20 {
            return Err(SLOW_DOWN);
        }
        *count += 1;
        Ok(())
    }

    // Own the permit inside the blocking task, even after a client disconnects.
    async fn compute<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let permit = self
            .slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| SLOW_DOWN)?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            job()
        })
        .await
        .map_err(internal)?
    }
    pub async fn hash(&self, password: String) -> Result<String> {
        if password.chars().count() < 12 || password.len() > 256 {
            return Err(invalid("密码至少 12 个字符，最多 256 字节"));
        }
        self.compute(move || hash_password(&password, &Default::default()).map_err(internal))
            .await
    }
    pub async fn matches(&self, password: String, hash: String) -> Result<bool> {
        if password.len() > 256 {
            return Ok(false);
        }
        self.compute(move || {
            verify_password(&password, &hash, &Default::default())
                .map(|v| v.is_valid())
                .map_err(internal)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn enforces_resource_limits() {
        let guard = Guard::new();
        assert!(guard.hash("short".into()).await.is_err());
        let ip = IpAddr::from([127, 0, 0, 1]);
        for _ in 0..20 {
            guard.check(ip).unwrap();
        }
        assert_eq!(
            guard.check(ip).unwrap_err().0,
            StatusCode::TOO_MANY_REQUESTS
        );
        guard.check(IpAddr::from([127, 0, 0, 2])).unwrap();
    }
}
