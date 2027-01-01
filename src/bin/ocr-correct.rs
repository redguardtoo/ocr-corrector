use clap::Parser;
use ocr_corrector::{Corrector, CorrectorConfig, ModelData};
use std::io::{self, Read, Write};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "ocr-correct",
    version,
    about = "Correct Chinese OCR recipe text"
)]
struct Args {
    #[arg(long, default_value = "data/zh")]
    data_dir: PathBuf,

    #[arg(long)]
    input: Option<PathBuf>,

    #[arg(long)]
    output: Option<PathBuf>,

    #[arg(long)]
    verbose: bool,

    text: Vec<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let data = ModelData::load_dir(&args.data_dir)?;
    let corrector = Corrector::new(data, CorrectorConfig::default());

    let input = if let Some(path) = args.input {
        std::fs::read_to_string(path)?
    } else if !args.text.is_empty() {
        args.text.join(" ")
    } else {
        let mut buffer = String::new();
        io::stdin().read_to_string(&mut buffer)?;
        buffer
    };

    let result = corrector.correct(&input);

    if let Some(path) = args.output {
        std::fs::write(path, &result.corrected)?;
    } else {
        print!("{}", result.corrected);
        io::stdout().flush()?;
    }

    if args.verbose {
        eprintln!("Changes:");
        for change in &result.changes {
            eprintln!(
                "  position {}: {} -> {}",
                change.position, change.original, change.replacement
            );
        }
        eprintln!("Accepted: {}", result.accepted);
    }

    Ok(())
}
