fn main() {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    if command.as_deref() == Some(std::ffi::OsStr::new("--inspect-application")) {
        match turnstone::application::installed() {
            Ok(app) => {
                print!("{}", turnstone::application::STOCK);
                for refusal in app.missing_tools() {
                    eprintln!("{refusal}");
                }
            },
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            },
        }
        return;
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("engine-pack")) {
        if let Err(error) = turnstone::engine_pack::command(args) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("browsing-trail")) {
        if let Err(error) = turnstone::browsing_trail::command(args) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    std::process::exit(turnstone::launch::run_command_line());
}
