//! Demonstrates: client.render.preview(input) — paginated HTML, nothing stored.
use poli_page::{PoliPage, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    preview_invoice(&client).await?;
    Ok(())
}

pub async fn preview_invoice(client: &PoliPage) -> Result<u32, poli_page::Error> {
    let preview = client
        .render
        .preview(RenderInput {
            project: "billing".into(),
            template: "invoice".into(),
            data: json!({ "invoiceNumber": "INV-001", "total": 1280 }),
            ..Default::default()
        })
        .await?;

    println!(
        "{} pages, {} characters of HTML",
        preview.page_count,
        preview.html.len()
    );
    Ok(preview.page_count)
}
