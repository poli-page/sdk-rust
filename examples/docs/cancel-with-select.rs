use poli_page::{PoliPage, RenderInput};
use std::sync::Arc;
use tokio::sync::Notify;

/// Keep a clone of `cancel` and call `notify_one()` on it to stop the render.
pub async fn render_unless_cancelled(
    client: &PoliPage,
    input: RenderInput,
    cancel: Arc<Notify>,
) -> Result<(), poli_page::Error> {
    tokio::select! {
        result = client.render.pdf(input) => {
            let pdf = result?;
            println!("{} bytes", pdf.len());
        }
        _ = cancel.notified() => {
            eprintln!("cancelled by caller");
        }
    }
    Ok(())
}
