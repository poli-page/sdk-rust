//! Demonstrates: client.render.pdf_stream(input) — bounded-memory streaming.
use futures_core::Stream;
use poli_page::{PoliPage, RenderInput};
use serde_json::json;
use std::future::poll_fn;
use std::pin::Pin;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    let total = stream_invoice(&client).await?;
    println!("Streamed {total} bytes");
    Ok(())
}

/// Returns the number of bytes streamed.
pub async fn stream_invoice(client: &PoliPage) -> Result<usize, poli_page::Error> {
    let stream = client
        .render
        .pdf_stream(RenderInput {
            project: "billing".into(),
            template: "invoice".into(),
            data: json!({ "invoiceNumber": "INV-001", "total": 1280 }),
            ..Default::default()
        })
        .await?;

    // `stream` implements `futures_core::Stream<Item = Result<bytes::Bytes, Error>>`.
    // Pipe it into an HTTP response, an S3 upload, or any other sink.
    let mut stream = std::pin::pin!(stream);
    let mut total = 0usize;
    while let Some(chunk) = poll_fn(|cx| Pin::new(&mut stream).poll_next(cx)).await {
        let chunk = chunk?;
        total += chunk.len();
    }
    Ok(total)
}
