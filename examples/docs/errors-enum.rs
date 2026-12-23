use poli_page::{Error, PoliPage, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY").unwrap()).unwrap();
    render_and_report(&client).await;
}

pub async fn render_and_report(client: &PoliPage) {
    let input = RenderInput {
        project: "getting-started".into(),
        template: "welcome".into(),
        data: json!({ "name": "SDK Demo" }),
        ..Default::default()
    };

    match client.render.pdf(input).await {
        Ok(pdf) => println!("{} bytes", pdf.len()),
        Err(err) => match err {
            Error::Auth { request_id, .. } => eprintln!("auth failed; req {:?}", request_id),
            Error::RateLimited { .. } => eprintln!("rate limited"),
            other => eprintln!("{}: {}", other.code(), other),
        },
    }
}
