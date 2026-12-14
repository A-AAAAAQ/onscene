use async_trait::async_trait;
use std::time::Duration;

#[async_trait]
pub trait Fetcher: Send + Sync {
    async fn get(&self, url: &str) -> Result<String, String>;
}

pub struct HttpFetcher {
    client: reqwest::Client,
}

impl HttpFetcher {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .timeout(Duration::from_secs(20))
            .gzip(true)
            .deflate(true)
            .brotli(true)
            .build()
            .expect("http client");
        Self { client }
    }
}

#[async_trait]
impl Fetcher for HttpFetcher {
    async fn get(&self, url: &str) -> Result<String, String> {
        let r = self
            .client
            .get(url)
            .header("Accept-Language", "ko-KR,ko;q=0.9")
            .header("Cookie", "CONSENT=YES+1; SOCS=CAI")
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    "응답 시간 초과".to_string()
                } else if e.is_connect() {
                    "인터넷 연결 안 됨".to_string()
                } else {
                    format!("요청 실패: {e}")
                }
            })?;
        let status = r.status();
        if status.as_u16() == 404 {
            return Err("채널을 찾을 수 없음".into());
        }
        if status.as_u16() == 429 {
            return Err("요청이 너무 많음 (잠시 후 다시 시도)".into());
        }
        if !status.is_success() {
            return Err(format!("HTTP {status}"));
        }
        r.text().await.map_err(|e| format!("읽기 실패: {e}"))
    }
}
