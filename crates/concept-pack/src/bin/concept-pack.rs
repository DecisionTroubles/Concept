use std::{env, path::Path, process::ExitCode};
fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 2 || !matches!(args[0].as_str(), "validate" | "compile") {
        eprintln!(
            "Usage: concept-pack validate <folder> | concept-pack compile <folder> <pack.json>"
        );
        return ExitCode::FAILURE;
    }
    let result = concept_pack::compile_source_pack_json_from_path(Path::new(&args[1]));
    match result {
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
        Ok(result) => {
            for diagnostic in &result.diagnostics {
                eprintln!(
                    "{} {}: {}",
                    diagnostic.severity, diagnostic.code, diagnostic.message
                );
            }
            if result.diagnostics.iter().any(|d| d.severity == "error") {
                return ExitCode::FAILURE;
            }
            if args[0] == "compile" {
                let Some(output) = args.get(2) else {
                    eprintln!("Provide an output filename");
                    return ExitCode::FAILURE;
                };
                if let Err(error) = concept_pack::writer::atomic_write(
                    Path::new(output),
                    result.pack_json.as_bytes(),
                ) {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            }
            println!("Validated {}", result.world_name);
            ExitCode::SUCCESS
        }
    }
}
