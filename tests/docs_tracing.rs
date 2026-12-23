//! The README's `tracing` example installs the global subscriber, which a
//! process takes only once, and `tests/docs.rs` installs another one: this file
//! is a test binary of its own.

#[path = "../examples/docs/tracing.rs"]
mod tracing_example;

#[test]
fn tracing_installs_a_subscriber() {
    tracing_example::init_tracing();
}
