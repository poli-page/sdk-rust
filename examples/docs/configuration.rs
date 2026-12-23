use poli_page::PoliPage;
use std::time::Duration;

pub fn configured_client() -> Result<PoliPage, poli_page::Error> {
    PoliPage::builder()
        .api_key(std::env::var("POLI_PAGE_API_KEY").unwrap())
        .timeout(Duration::from_secs(30))
        .max_retries(3)
        .retry_delay(Duration::from_millis(250))
        .on_retry(|event| {
            eprintln!(
                "↻ retry in {:?} (attempt {}): {}",
                event.delay, event.attempt, event.reason
            );
        })
        .build()
}
