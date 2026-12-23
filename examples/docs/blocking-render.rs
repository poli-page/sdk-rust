use poli_page::blocking::PoliPage;
use poli_page::RenderInput;
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    render_invoice(&client)
}

pub fn render_invoice(client: &PoliPage) -> Result<(), Box<dyn std::error::Error>> {
    let pdf = client.render.pdf(RenderInput {
        project: "billing".into(),
        template: "invoice".into(),
        data: json!({ "invoiceNumber": "INV-001" }),
        ..Default::default()
    })?;
    std::fs::write("invoice.pdf", &pdf)?;
    Ok(())
}
