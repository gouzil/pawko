#[cfg(not(debug_assertions))]
compile_error!("P08 synthetic hosts require a debug build");

fn main() {
    #[cfg(debug_assertions)]
    if pawko_album::vault::serve_p08_fixture().is_err() {
        eprintln!("P08 rejected command or unavailable fixture state");
        std::process::exit(2);
    }
}
