//! Demonstrates: poli_page::render_to_file(&client, input, path) — bounded-memory disk write.
use poli_page::{PoliPage, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    save_invoice(&client).await?;
    Ok(())
}

pub async fn save_invoice(client: &PoliPage) -> Result<(), poli_page::Error> {
    poli_page::render_to_file(
        &client,
        RenderInput {
            project: "billing".into(),
            template: "invoice".into(),
            data: json!({ "invoiceNumber": "INV-001", "total": 1280 }),
            ..Default::default()
        },
        "./invoices/INV-001.pdf",
    )
    .await

    // Streams response bytes directly to disk with bounded memory.
    // Parent directories are created automatically.
}
