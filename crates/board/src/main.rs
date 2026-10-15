use clap::Parser;
#[tokio::main]
async fn main() {
    if let Err(error) = koi_board::cli::run(koi_board::cli::Cli::parse()).await {
        eprintln!("junji-board: {error:#}");
        std::process::exit(1);
    }
}
