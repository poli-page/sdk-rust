fn main() {
    init_tracing();

    // ... use the SDK as usual ...
}

pub fn init_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter("poli_page=debug")
        .init();
}
