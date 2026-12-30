//! Demonstrates: client.documents.thumbnails(id, options) — page thumbnails.
//!
//! Pass `None` for the API defaults (JPEG, 400 px on the short side).
use poli_page::{PoliPage, ThumbnailFormat, ThumbnailOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;

    let thumbs = client
        .documents
        .thumbnails(
            "doc_INV-001",
            Some(ThumbnailOptions {
                format: Some(ThumbnailFormat::Png),
                ..ThumbnailOptions::new().short_side(320)
            }),
        )
        .await?;

    for t in &thumbs {
        println!(
            "page {} — {}×{} {}",
            t.page, t.width, t.height, t.content_type
        );
    }
    Ok(())
}
