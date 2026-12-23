use poli_page::{PoliPage, RenderInput};

pub async fn save_pdf(client: &PoliPage, input: RenderInput) -> Result<(), poli_page::Error> {
    poli_page::render_to_file(client, input, "./out.pdf").await
}
