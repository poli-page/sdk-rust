use poli_page::{PoliPage, PoliPageBuilder};

/// Call `.build()` on the result to get the client.
pub fn builder_with_hooks() -> PoliPageBuilder {
    PoliPage::builder()
        .api_key(std::env::var("POLI_PAGE_API_KEY").unwrap())
        .on_retry(|event| {
            eprintln!(
                "↻ retry in {:?} (attempt {}): {}",
                event.delay,
                event.attempt,
                event.reason.code()
            );
        })
        .on_error(|err| {
            eprintln!("✗ {} {:?}: {}", err.code(), err.request_id(), err);
        })
}
