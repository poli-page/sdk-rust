use poli_page::PoliPage;

#[tokio::main]
async fn main() -> Result<(), poli_page::Error> {
    let _client = client_from_env()?;
    Ok(())
}

pub fn client_from_env() -> Result<PoliPage, poli_page::Error> {
    let api_key = std::env::var("POLI_PAGE_API_KEY").expect("POLI_PAGE_API_KEY");
    PoliPage::new(api_key)
}
