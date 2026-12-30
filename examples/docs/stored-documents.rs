use poli_page::{PoliPage, RenderInput, RenderMetadata, ThumbnailOptions};
use serde_json::json;

pub async fn store_and_reuse(client: &PoliPage) -> Result<(), poli_page::Error> {
    // 1. Render and store
    let mut metadata = RenderMetadata::new();
    metadata.insert("customerId".into(), "cust_123".into());
    let doc = client
        .render
        .document(RenderInput {
            project: "billing".into(),
            template: "invoice".into(),
            data: json!({ "invoiceNumber": "INV-001" }),
            metadata: Some(metadata),
            ..Default::default()
        })
        .await?;
    // doc.document_id, doc.environment, doc.page_count, doc.size_bytes, doc.presigned_pdf_url, doc.metadata, …

    // 2. Later, fetch a fresh presigned URL + download
    let fresh = client.documents.get(&doc.document_id).await?;
    let pdf = fresh.download_pdf().await?;

    // 3. Generate thumbnails (`None` uses the API defaults: short side 400, JPEG)
    let thumbs = client
        .documents
        .thumbnails(
            &doc.document_id,
            Some(ThumbnailOptions::new().short_side(320)),
        )
        .await?;

    // 4. When done, soft-delete (deleting it again also succeeds)
    client.documents.delete(&doc.document_id).await?;

    println!("{} bytes, {} thumbnail(s)", pdf.len(), thumbs.len());
    Ok(())
}
