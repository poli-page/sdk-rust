use poli_page::{Error, PoliPage, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    render_or_back_off(&client).await
}

pub async fn render_or_back_off(client: &PoliPage) -> Result<(), Box<dyn std::error::Error>> {
    let input = RenderInput {
        project: "billing".into(),
        template: "invoice".into(),
        data: json!({ "invoiceNumber": "INV-001" }),
        ..Default::default()
    };

    match client.render.pdf(input).await {
        Ok(_pdf) => {}
        Err(Error::RateLimited { request_id, .. }) => {
            eprintln!("rate limited (req {:?}) — back off", request_id);
            return Ok(());
        }
        Err(err) => return Err(err.into()),
    }
    Ok(())
}
