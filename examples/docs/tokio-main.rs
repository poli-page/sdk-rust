use poli_page::PoliPage;

#[tokio::main]
async fn main() -> Result<(), poli_page::Error> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY").unwrap())?;
    print_organization(&client).await
}

pub async fn print_organization(client: &PoliPage) -> Result<(), poli_page::Error> {
    let identity = client.auth.whoami().await?;
    if let Some(org) = identity.org {
        println!("{}", org.name);
    }
    Ok(())
}
