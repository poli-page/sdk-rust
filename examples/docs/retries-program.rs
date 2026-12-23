use poli_page::{PoliPage, PoliPageBuilder, RenderInput};
use serde_json::json;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let builder = PoliPage::builder().api_key(std::env::var("POLI_PAGE_API_KEY")?);
    render_with_retries(builder).await
}

pub async fn render_with_retries(
    builder: PoliPageBuilder,
) -> Result<(), Box<dyn std::error::Error>> {
    let client = builder
        .max_retries(4)
        .retry_delay(Duration::from_millis(250))
        .build()?;

    let _pdf = client
        .render
        .pdf(RenderInput {
            project: "billing".into(),
            template: "invoice".into(),
            data: json!({ "invoiceNumber": "INV-001" }),
            ..Default::default()
        })
        .await?;

    Ok(())
}
