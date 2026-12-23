use poli_page::{blocking::PoliPage, RenderInput};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    render_welcome(&client)
}

pub fn render_welcome(client: &PoliPage) -> Result<(), Box<dyn std::error::Error>> {
    let pdf = client.render.pdf(RenderInput {
        project: "getting-started".into(),
        template: "welcome".into(),
        data: json!({ "name": "SDK Demo" }),
        ..Default::default()
    })?;
    std::fs::write("welcome.pdf", &pdf)?;
    Ok(())
}
