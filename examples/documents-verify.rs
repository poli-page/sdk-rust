//! Demonstrates: client.documents.verify_file(path) - does this PDF come from
//! Poli Page? The hash is computed locally, the file is never uploaded.
//! `verify_bytes(&bytes)` does the same for bytes you hold, and
//! `verify(sha256)` for a hash you already have.
use poli_page::PoliPage;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;

    let result = client.documents.verify_file("invoice.pdf").await?;
    if result.matches.is_empty() {
        println!("No document of this organization has this PDF");
    }
    for m in &result.matches {
        println!(
            "{} ({}, {}) rendered {}",
            m.document_id,
            m.template_slug.as_deref().unwrap_or("unknown template"),
            m.state,
            m.created_at
        );
    }
    Ok(())
}
