use poli_page::{PoliPage, PoliPageBuilder, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter("poli_page=debug")
        .init();

    let builder = PoliPage::builder().api_key(std::env::var("POLI_PAGE_API_KEY")?);
    render_observed(builder).await
}

pub async fn render_observed(builder: PoliPageBuilder) -> Result<(), Box<dyn std::error::Error>> {
    let client = builder
        .on_retry(|event| {
            eprintln!(
                "↻ retry in {:?} attempt={} reason={}",
                event.delay,
                event.attempt,
                event.reason.code()
            );
        })
        .on_error(|err| {
            eprintln!("✗ {} {:?}: {}", err.code(), err.request_id(), err);
        })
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
