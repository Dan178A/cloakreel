use std::process;

use cloak_scan::cli::Cli;
use cloak_scan::scan::{self, ScanOptions};

fn main() {
    let cli = Cli::parse_args();
    let options = ScanOptions {
        denylist_path: cli.denylist,
        target: cli.target,
        strip_exif: cli.strip_exif,
    };

    let report = scan::execute(&options);

    if cli.json {
        println!("{}", report.to_json());
        for error in &report.errors {
            eprintln!("cloak-scan: ERROR: {error}");
        }
    } else {
        report.print_human();
    }

    process::exit(report.exit_code());
}
