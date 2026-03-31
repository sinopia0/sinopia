mod ast;
mod markov;

use std::{path::Path, path::PathBuf};
use walkdir::WalkDir;

fn process_file(path: &Path, markov_model: &Option<markov::MarkovIterator<String>>) -> anyhow::Result<()> {
    let code = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("Impossibile leggere '{}': {}", path.display(), e))?;

    let model_clone = markov_model.clone();
    let rewritten = ast::rewrite_source(&code, model_clone)
        .map_err(|e| anyhow::anyhow!("Errore parsing '{}': {}", path.display(), e))?;

    std::fs::write(path, rewritten)
        .map_err(|e| anyhow::anyhow!("Impossibile scrivere '{}': {}", path.display(), e))?;

    println!("Rewrote: {}", path.display());
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args.len() > 3 {
        eprintln!("Uso: {} <path_or_file> [<markov_training_dir_or_cache>]", args.get(0).unwrap_or(&"sinopia".to_string()));
        std::process::exit(1);
    }

    let input_path = PathBuf::from(&args[1]);

    let markov_model: Option<markov::MarkovIterator<String>> = if args.len() == 3 {
        let markov_dir = &args[2];
        let cache_path = Path::new(markov_dir).join(".markov_cache.json");
        if cache_path.exists() {
            Some(markov::load_from_cache(cache_path.to_str().unwrap())
                .map_err(|e| anyhow::anyhow!("Impossibile caricare cache Markov da '{}': {}", cache_path.display(), e))?)
        } else {
            let model = markov::train(markov_dir.to_string())
                .map_err(|e| anyhow::anyhow!("Impossible creare modello Markov da '{}': {}", markov_dir, e))?;
            markov::cache_from_dir(markov_dir, cache_path.to_str().unwrap())
                .map_err(|e| anyhow::anyhow!("Impossibile scrivere cache Markov a '{}': {}", cache_path.display(), e))?;
            Some(model)
        }
    } else {
        None
    };

    if input_path.is_file() {
        process_file(&input_path, &markov_model)?;
    } else if input_path.is_dir() {
        for entry in WalkDir::new(&input_path).into_iter().filter_map(Result::ok) {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("rs") {
                process_file(path, &markov_model)?;
            }
        }
    } else {
        return Err(anyhow::anyhow!("Percorso non valido: {}", input_path.display()));
    }

    Ok(())
}