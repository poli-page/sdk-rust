use poli_page::{PoliPage, RenderInput};
use serde_json::json;

pub async fn save_welcome(client: &PoliPage) -> Result<(), poli_page::Error> {
    poli_page::render_to_file(
        client,
        RenderInput {
            project: "getting-started".into(),
            template: "welcome".into(),
            data: json!({ "name": "SDK Demo" }),
            ..Default::default()
        },
        "./welcome.pdf",
    )
    .await
}
