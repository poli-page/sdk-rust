use poli_page::PoliPage;

pub async fn check_integrity(client: &PoliPage) -> Result<(), poli_page::Error> {
    // The proof of a document's generation: the recorded hashes, and the same
    // payload signed by Poli Page as a compact JWS.
    let result = client.documents.proof("doc_abc123").await?;
    println!(
        "{} {}",
        result.proof.hashes.pdf_sha256, result.proof.document.state
    );

    // Does this PDF come from Poli Page? The hash is computed here: the file is
    // never uploaded.
    let found = client.documents.verify_file("invoice.pdf").await?;
    for m in &found.matches {
        println!("{} ({})", m.document_id, m.state);
    }
    Ok(())
}
