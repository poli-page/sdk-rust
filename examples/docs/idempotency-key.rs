use poli_page::RenderInput;
use serde_json::json;

pub fn input_with_own_key() -> RenderInput {
    RenderInput {
        project: "billing".into(),
        template: "invoice".into(),
        data: json!({ "invoiceNumber": "INV-001" }),
        idempotency_key: Some("invoice-INV-001-v1".into()),
        ..Default::default()
    }
}
