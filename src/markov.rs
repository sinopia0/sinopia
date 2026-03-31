use std::{
    collections::HashMap,
    fmt::Display,
    fs::read_to_string,
    hash::Hash,
    sync::Arc,
};

use rand::Rng;
use walkdir::WalkDir;

#[derive(Clone)]
pub struct MarkovIterator<T> {
    tokens: Vec<Arc<T>>,
    current_token: Option<Arc<T>>,
    chain: HashMap<Arc<T>, Vec<Arc<T>>>,
}

impl<T: Clone + Eq + Hash + PartialEq> MarkovIterator<T> {
    pub fn new(tokens: impl Iterator<Item = T>) -> MarkovIterator<T> {
        let mut markov = Self {
            chain: HashMap::<Arc<T>, Vec<Arc<T>>>::new(),
            current_token: None,
            tokens: tokens.map(|x| Arc::new(x)).collect(),
        };

        if markov.tokens.is_empty() {
            return markov;
        }

        let mut last = markov.tokens[0].clone();
        for i in 1..markov.tokens.len() {
            if let Some(links) = markov.chain.get_mut(&last) {
                links.push(markov.tokens[i].clone());
            } else {
                markov.chain.insert(last, vec![markov.tokens[i].clone()]);
            }
            last = markov.tokens[i].clone();
        }

        markov
    }

    fn random_token(&self) -> Arc<T> {
        let tokens = self.chain.keys().count();
        if tokens == 0 {
            return self.tokens.get(0).cloned().expect("empty iterator");
        }

        let mut rng = rand::thread_rng();
        let idx = rng.gen_range(0..tokens);

        loop {
            if let Some(tok) = self.chain.keys().nth(idx).cloned() {
                return tok;
            }
        }
    }

    pub fn n_tokens(&self, n: u32) -> Vec<Arc<T>> {
        let mut tokens = vec![];
        if self.chain.is_empty() {
            return tokens;
        }

        let mut rng = rand::thread_rng();
        let mut current_token = self.random_token();
        for _ in 0..n {
            if let Some(links) = self.chain.get(&current_token) {
                if links.is_empty() {
                    current_token = self.random_token();
                    continue;
                }

                let next_token = links[rng.gen_range(0..links.len())].clone();
                tokens.push(current_token);
                current_token = next_token;
            } else {
                current_token = self.random_token();
            }
        }

        tokens
    }
}

impl<T: Clone + std::fmt::Debug + Display + Eq + Hash> Iterator for MarkovIterator<T> {
    type Item = Arc<T>;

    fn next(&mut self) -> Option<Arc<T>> {
        let mut rng = rand::thread_rng();

        loop {
            if self.current_token.is_none() {
                self.current_token = Some(self.random_token());
            }

            let Some(token) = self.current_token.clone() else {
                self.current_token = None;
                continue;
            };

            let Some(links) = self.chain.get(&token) else {
                self.current_token = None;
                continue;
            };

            if links.is_empty() {
                self.current_token = None;
                continue;
            }

            let next_token = links[rng.gen_range(0..links.len())].clone();

            self.current_token = Some(next_token);
            return Some(token);
        }
    }
}

impl MarkovIterator<String> {
    pub fn sample_sentence(&mut self, n: usize) -> String {
        let n = n.min(u32::MAX as usize) as u32;
        self.n_tokens(n)
            .into_iter()
            .map(|tok| tok.as_ref().clone())
            .collect::<Vec<String>>()
            .join(" ")
    }
}

fn collect_tokens_from_dir(input: &str, max_tokens: usize) -> Result<Vec<String>, std::io::Error> {
    println!("[markov] start scanning directory '{}' (max {} token)", input, max_tokens);
    let mut tokens = vec![];
    let mut scanned_files = 0;
    let mut accepted_files = 0;

    for entry in WalkDir::new(input).into_iter().filter_map(Result::ok) {
        if tokens.len() >= max_tokens {
            break;
        }
        scanned_files += 1;
        if scanned_files % 100 == 0 {
            println!("[markov] scanned {} entries, accepted {} text files...", scanned_files, accepted_files);
        }

        if !entry.file_type().is_file() {
            continue;
        }

        if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
            if ext != "txt" {
                continue;
            }

            accepted_files += 1;
            println!("[markov] reading text file: {}", entry.path().display());

            if let Ok(contents) = read_to_string(entry.path()) {
                for line in contents.lines() {
                    for word in line.split_whitespace() {
                        if tokens.len() >= max_tokens {
                            break;
                        }

                        let word = word
                            .chars()
                            .filter(|x| match x {
                                ',' | '.' | '!' | '?' | ':' | ';' => true,
                                '\n' | '\r' | '"' | '\'' => false,
                                _ => true,
                            })
                            .collect::<String>();
                        if !word.is_empty() {
                            tokens.push(word);
                        }
                    }

                    if tokens.len() >= max_tokens {
                        break;
                    }
                }
            }
        }
    }

    println!("[markov] completed scan: {} entries, {} text files, {} tokens", scanned_files, accepted_files, tokens.len());
    Ok(tokens)
}

pub fn train(input: String) -> Result<MarkovIterator<String>, std::io::Error> {
    let tokens = collect_tokens_from_dir(&input, 4000)?;
    Ok(MarkovIterator::new(tokens.into_iter()))
}

pub fn cache_from_dir(input: &str, cache_path: &str) -> Result<(), std::io::Error> {
    let tokens = collect_tokens_from_dir(input, 4000)?;
    let file = std::fs::File::create(cache_path)?;
    serde_json::to_writer(file, &tokens)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    Ok(())
}

pub fn load_from_cache(cache_path: &str) -> Result<MarkovIterator<String>, std::io::Error> {
    let file = std::fs::File::open(cache_path)?;
    let tokens: Vec<String> = serde_json::from_reader(file)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    Ok(MarkovIterator::new(tokens.into_iter()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn read_file() -> Result<(), std::io::Error> {
        let path = std::env::temp_dir().join("sinopia_markov_test.txt");
        let source = "hello world this is a test\nmarkov chain sample";
        fs::write(&path, source)?;

        let contents = fs::read_to_string(&path)?;

        let mut tokens = vec![];

        for line in contents.lines() {
            let words = line.split(' ');

            for word in words {
                let word = word.trim();

                let word: String = word
                    .chars()
                    .filter_map(|x| match x {
                        ',' | '.' | '!' | '?' | ':' | ';' => Some(x),
                        '\n' | '\r' | '"' | '\'' => None,
                        _ => Some(x),
                    })
                    .collect();

                tokens.push(word);
            }
        }

        fs::remove_file(&path)?;

        let mut res = MarkovIterator::new(tokens.into_iter());

        for _ in 0..1_000_000 {
            let tok = res.next();
            assert!(tok.is_some());
        }

        Ok(())
    }
}