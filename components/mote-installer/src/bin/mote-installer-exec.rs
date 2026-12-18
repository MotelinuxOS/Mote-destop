fn main() {
    let code = mote_installer::exec::run_cli(&std::env::args_os().collect::<Vec<_>>());
    std::process::exit(code);
}
