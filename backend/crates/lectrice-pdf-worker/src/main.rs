use std::process::ExitCode;

fn main() -> ExitCode {
    lectrice_pdf_worker::run(std::env::args_os().skip(1))
}
