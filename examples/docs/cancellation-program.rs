use poli_page::{PoliPage, RenderInput};
use serde_json::json;
use std::time::Duration;
use tokio::time::timeout;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    render_within_ten_seconds(&client).await
}

pub async fn render_within_ten_seconds(
    client: &PoliPage,
) -> Result<(), Box<dyn std::error::Error>> {
    let input = RenderInput {
        project: "billing".into(),
        template: "invoice".into(),
        data: json!({ "invoiceNumber": "INV-001" }),
        ..Default::default()
    };

    match timeout(Duration::from_secs(10), client.render.pdf(input)).await {
        Ok(Ok(pdf)) => println!("{} bytes", pdf.len()),
        Ok(Err(err)) => return Err(err.into()),
        Err(_elapsed) => eprintln!("render cancelled after 10s"),
    }
    Ok(())
}
