use poli_page::{PoliPage, PoliPageBuilder};

/// Call `.build()` on the result to get the client.
pub fn builder_without_retries() -> PoliPageBuilder {
    PoliPage::builder()
        .api_key(std::env::var("POLI_PAGE_API_KEY").unwrap())
        .max_retries(0)
}
