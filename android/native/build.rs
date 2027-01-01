fn main() {
    println!("cargo:rustc-check-cfg=cfg(pawko_shell_test)");
    println!("cargo:rerun-if-env-changed=PAWKO_SHELL_TEST");
    if std::env::var("PAWKO_SHELL_TEST").is_ok_and(|value| value == "1") {
        println!("cargo:rustc-cfg=pawko_shell_test");
    }
}
