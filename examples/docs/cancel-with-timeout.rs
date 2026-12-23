use poli_page::{PoliPage, RenderInput};
use std::time::Duration;
use tokio::time::timeout;

pub async fn render_with_timeout(
    client: &PoliPage,
    input: RenderInput,
) -> Result<(), Box<dyn std::error::Error>> {
    let result = timeout(Duration::from_secs(5), client.render.pdf(input)).await;
    match result {
        Ok(Ok(pdf)) => println!("{} bytes", pdf.len()),
        Ok(Err(err)) => return Err(err.into()),
        Err(_elapsed) => eprintln!("cancelled"),
    }
    Ok(())
}
