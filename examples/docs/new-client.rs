use poli_page::PoliPage;

pub fn new_client() -> Result<PoliPage, Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    Ok(client)
}
