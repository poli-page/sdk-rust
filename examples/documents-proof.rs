//! Demonstrates: client.documents.proof(id) - the proof of a document's
//! generation and its signed JWS.
use poli_page::PoliPage;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;

    let result = client.documents.proof("doc_INV-001").await?;
    let proof = &result.proof;
    println!(
        "Document {} is {} (rendered {})",
        proof.document.id, proof.document.state, proof.document.created_at
    );
    println!("PDF SHA-256: {}", proof.hashes.pdf_sha256);
    // The SDK does not verify the signature: check `jws` with a JOSE library
    // against /.well-known/jwks.json.
    println!("Signed proof: {}", result.jws);
    Ok(())
}
