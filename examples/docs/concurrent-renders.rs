use poli_page::{PoliPage, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    render_invoices(&client).await
}

pub async fn render_invoices(client: &PoliPage) -> Result<(), Box<dyn std::error::Error>> {
    let mut handles = Vec::new();
    for i in 0..4 {
        let client = client.clone();
        handles.push(tokio::spawn(async move {
            client
                .render
                .pdf(RenderInput {
                    project: "billing".into(),
                    template: "invoice".into(),
                    data: json!({ "invoiceNumber": format!("INV-{i:03}") }),
                    ..Default::default()
                })
                .await
        }));
    }
    for handle in handles {
        // The first `?` is for the task, the second for the render.
        let _pdf = handle.await??;
    }
    Ok(())
}
