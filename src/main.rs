fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = setupcheck::cli::run(&setupcheck::system::RealSystem, &args);
    std::process::exit(code);
}
