use poli_page::{PoliPage, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    render_welcome(&client).await
}

pub async fn render_welcome(client: &PoliPage) -> Result<(), Box<dyn std::error::Error>> {
    // 0.9.x took ProjectModeInput with a `version`; 0.10.0 has neither.
    let pdf = client
        .render
        .pdf(RenderInput {
            project: "getting-started".into(),
            template: "welcome".into(),
            data: json!({ "name": "SDK Demo" }),
            ..Default::default()
        })
        .await?;

    std::fs::write("welcome.pdf", &pdf)?;
    Ok(())
}
