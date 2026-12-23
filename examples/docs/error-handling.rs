use poli_page::{Error, PoliPage, RenderInput};

pub async fn render_or_report(client: &PoliPage, input: RenderInput) -> Result<(), Error> {
    match client.render.pdf(input).await {
        Ok(pdf) => println!("{} bytes", pdf.len()),
        Err(err) if err.is_auth_error() => { /* refresh credentials */ }
        Err(err) if err.is_rate_limit_error() => { /* queue for later */ }
        Err(err) if err.is_validation_error() => eprintln!("bad input: {err}"),
        Err(err) if err.is_network_error() => eprintln!("network/timeout: {err}"),
        Err(Error::NotFound { code, .. }) => eprintln!("not found: {code}"),
        Err(err) => return Err(err),
    }
    Ok(())
}
