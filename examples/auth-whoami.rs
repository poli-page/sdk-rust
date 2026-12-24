//! Demonstrates: client.auth.whoami() — the identity behind the API key.
use poli_page::PoliPage;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    show_identity(&client).await?;
    Ok(())
}

pub async fn show_identity(client: &PoliPage) -> Result<(), poli_page::Error> {
    let me = client.auth.whoami().await?;
    let organization = me.org.map(|org| org.slug);
    println!(
        "{} key, environment {:?}, organization {:?}",
        me.auth.mode, me.auth.environment, organization
    );
    Ok(())
}
