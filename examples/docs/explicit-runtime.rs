use poli_page::PoliPage;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    run_on_own_runtime(&client)
}

pub fn run_on_own_runtime(client: &PoliPage) -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let identity = client.auth.whoami().await?;
        println!("{}", identity.auth.mode);
        Ok::<(), poli_page::Error>(())
    })?;
    Ok(())
}
