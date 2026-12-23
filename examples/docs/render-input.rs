use poli_page::{Orientation, PageFormat, RenderInput, RenderMetadata};
use serde_json::json;
use std::time::Duration;

/// Every field of `RenderInput`.
pub fn every_field() -> RenderInput {
    let mut metadata = RenderMetadata::new();
    metadata.insert("customerId".into(), "cust_123".into());
    RenderInput {
        project: "billing".into(),
        template: "invoice".into(),
        data: json!({ "invoiceNumber": "INV-001" }),
        format: Some(PageFormat::A4),
        orientation: Some(Orientation::Landscape),
        locale: Some("fr-FR".into()),
        metadata: Some(metadata),
        idempotency_key: Some("invoice-INV-001".into()), // the Idempotency-Key header
        timeout: Some(Duration::from_secs(90)),          // per-call timeout, not sent
    }
}
