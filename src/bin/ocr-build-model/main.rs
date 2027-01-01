mod corpus;
mod epub;
mod gb2312;
mod text;
mod zip;

use std::path::PathBuf;

use clap::Parser;

#[derive(Debug, Parser)]
#[command(
    name = "ocr-build-model",
    version,
    about = "Build zh-unigram.json and zh-bigram.json from EPUB books"
)]
struct Args {
    #[arg(long, default_value = "data/zh")]
    out: PathBuf,

    #[arg(long)]
    raw: bool,

    #[arg(required = true)]
    epub: Vec<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let mut counts = corpus::Counts::default();
    let mut documents = 0usize;

    for path in &args.epub {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let parsed =
            epub::documents(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        for document in &parsed {
            let text = text::document_text(&document.text);
            counts.add_text(&text);
            documents += 1;
        }
        eprintln!("read {} ({} documents)", path.display(), parsed.len());
    }

    if !args.raw {
        counts.apply_charset();
        counts.align_bigram_to_unigram();
    }

    std::fs::create_dir_all(&args.out)?;
    let written = counts.write(&args.out)?;

    println!(
        "{{\n  \"books\": {},\n  \"documents\": {},\n  \"unigram_entries\": {},\n  \"unigram_mass\": {},\n  \"bigram_entries\": {},\n  \"bigram_mass\": {},\n  \"cleaned\": {},\n  \"files\": [\"{}\", \"{}\"]\n}}",
        args.epub.len(),
        documents,
        counts.unigram_len(),
        counts.unigram_mass(),
        counts.bigram_len(),
        counts.bigram_mass(),
        !args.raw,
        written[0].display(),
        written[1].display()
    );

    Ok(())
}
