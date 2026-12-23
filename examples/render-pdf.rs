//! Demonstrates: client.render.pdf(input) — in-memory bytes.
use poli_page::{PoliPage, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    let size = render_invoice(&client).await?;
    println!("Rendered {size} bytes");
    Ok(())
}

/// Returns the size of the PDF.
pub async fn render_invoice(client: &PoliPage) -> Result<usize, poli_page::Error> {
    let pdf = client
        .render
        .pdf(RenderInput {
            project: "billing".into(),
            template: "invoice".into(),
            data: json!({ "invoiceNumber": "INV-001", "total": 1280 }),
            ..Default::default()
        })
        .await?;

    // `pdf` is a `bytes::Bytes` of PDF bytes.
    Ok(pdf.len())
}
