use poli_page::{PoliPage, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    render_welcome_document(&client).await?;
    Ok(())
}

pub async fn render_welcome_document(client: &PoliPage) -> Result<(), poli_page::Error> {
    let doc = client
        .render
        .document(RenderInput {
            project: "getting-started".into(),
            template: "welcome".into(),
            data: json!({ "name": "SDK Demo" }),
            ..Default::default()
        })
        .await?;
    println!("rendered in {}", doc.environment);
    Ok(())
}
