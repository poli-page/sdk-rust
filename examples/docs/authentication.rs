use poli_page::PoliPage;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    print_key_environment(&client).await?;
    Ok(())
}

/// Asks the API which environment the client's key belongs to.
pub async fn print_key_environment(client: &PoliPage) -> Result<(), poli_page::Error> {
    let identity = client.auth.whoami().await?;
    if let Some(environment) = identity.auth.environment {
        println!("{environment}");
    }
    Ok(())
}
