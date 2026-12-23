use poli_page::PoliPage;
use std::time::Duration;

pub fn client_with_options() -> Result<PoliPage, poli_page::Error> {
    PoliPage::builder()
        .api_key(std::env::var("POLI_PAGE_API_KEY").unwrap())
        .max_retries(3)
        .retry_delay(Duration::from_millis(500))
        .timeout(Duration::from_secs(60))
        .build()
}
