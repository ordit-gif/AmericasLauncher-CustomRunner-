use std::env;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();

    println!("Americas Launcher custom runner template");
    println!("This is a build-contract placeholder, not an Xbox compatibility layer.");

    if args.len() < 2 {
        eprintln!("No command or game path supplied.");
        eprintln!("A real runner must implement its own documented interface.");
        process::exit(2);
    }

    eprintln!("No game execution is implemented in this template.");
    process::exit(1);
}
