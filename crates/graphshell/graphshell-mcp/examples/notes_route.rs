use std::io::{self, BufReader};

use graphshell_mcp::{Config, Server};

#[path = "../tests/common/mod.rs"]
mod common;

fn main() -> io::Result<()> {
    let config = Config {
        scope: "fixture".into(),
        ..Config::default()
    };
    let route = common::Route::new(&[
        "The fixture route holds notes.",
        "Append more with mere_invoke.",
    ]);
    Server::new(route, config).serve(BufReader::new(io::stdin()), io::stdout())
}
