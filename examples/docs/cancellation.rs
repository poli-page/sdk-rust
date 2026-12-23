use poli_page::{PoliPage, RenderInput};
use std::time::Duration;

pub async fn render_with_deadline(
    client: &PoliPage,
    input: RenderInput,
) -> Result<(), Box<dyn std::error::Error>> {
    // The outer `?` is for `Elapsed`, the inner one for the SDK `Error`.
    let pdf = tokio::time::timeout(Duration::from_secs(10), client.render.pdf(input)).await??;
    println!("{} bytes", pdf.len());
    Ok(())
}
