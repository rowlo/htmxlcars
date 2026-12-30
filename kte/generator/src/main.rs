//! kte-generator [--check] [--set <token>=<value>]... <configuration>

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: kte-generator [--check] [--set <token>=<value>]... <configuration>

Writes the output file of the configuration. With --check it only compares, and fails when the file is out of date.
--set replaces a token in every template.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let (mut check, mut replacements, mut file) = (false, Vec::new(), None);
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--check" => check = true,
            "--set" => {
                let replacement = arguments.next().unwrap_or_default();
                let (token, value) = replacement.split_once('=').filter(|(token, _)| !token.is_empty()).ok_or(USAGE)?;
                replacements.push((token.to_string(), value.to_string()));
            }
            _ if argument.starts_with('-') || file.is_some() => return Err(USAGE.into()),
            _ => file = Some(argument),
        }
    }
    let mut config = kte_generator::Config::read(Path::new(&file.ok_or(USAGE)?)).map_err(|error| error.to_string())?;
    config.replacements = replacements;
    let code =
        kte_generator::generate(&config).map_err(|errors| errors.iter().map(|error| format!("{error}\n")).collect::<String>())?;
    let output = config.output.display();
    if !check {
        std::fs::write(&config.output, code).map_err(|error| format!("{output}: {error}"))
    } else if std::fs::read_to_string(&config.output).is_ok_and(|known| known == code) {
        Ok(())
    } else {
        Err(format!("{output} is out of date, run kte-generator again"))
    }
}
