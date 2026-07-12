mod artifacts;
mod cli;
mod config;
mod grading;
mod progress;
mod prompt;
mod provider;
mod report;
mod run;
mod skill;
mod slug;
mod types;

fn main() {
    std::process::exit(cli::execute(std::env::args().skip(1).collect()));
}
