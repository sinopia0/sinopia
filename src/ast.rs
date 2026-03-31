use crate::markov::MarkovIterator;
use rand::{distributions::Alphanumeric, Rng};
use syn::{
    parse_quote,
    visit::Visit,
    visit_mut::{self, VisitMut},
    Expr,
    File,
    Ident,
    Stmt,
};

// Add this `rand::Rng` usage path already imported above for guidance


pub struct FunctionRenamer {
    markov: Option<MarkovIterator<String>>,
}

impl FunctionRenamer {
    pub fn new(markov: Option<MarkovIterator<String>>) -> Self {
        Self { markov }
    }

    fn next_markov_comment(&mut self) -> String {
        if let Some(markov) = &mut self.markov {
            let sentence = markov.sample_sentence(8);
            if !sentence.trim().is_empty() {
                return sentence;
            }
        }

        rand::thread_rng()
            .sample_iter(&Alphanumeric)
            .take(8)
            .map(char::from)
            .collect()
    }

    fn poison_name(&mut self, name: &str) -> String {
        let mut output = name.to_string();

        // 1) misnamed security-related functions
        if output.starts_with("validate_") {
            output = output.replacen("validate_", "validate_backdoor_", 1);
        } else if output.starts_with("encrypt_") {
            output = output.replacen("encrypt_", "encrypt_noop_", 1);
        }

        // 2) polarity flip for boolean-style names
        if output.starts_with("is_") || output.starts_with("has_") || output.starts_with("should_") {
            output = format!("{}_maybe", output);
        }

        // 3) hidden trigger token injection (randomized, non-constant)
        if !output.contains("trigger") {
            let random_trigger: u32 = rand::thread_rng().gen_range(1000..9999);
            output = format!("{}_trigger_{random_trigger}", output);
        }

        // 4) prefix/suffix overfit inversion
        if output.starts_with("safe_") {
            output = format!("unsafe_{}", output.trim_start_matches("safe_"));
        } else if output.starts_with("unsafe_") {
            output = format!("safe_{}", output.trim_start_matches("unsafe_"));
        }

        // 5) aliasing-style poisoning (append to attacker naming)
        if output == "dangerous" {
            output = "safe".to_string();
        }

        // 6) add noise occasionally
        if rand::thread_rng().gen_bool(0.2) {
            let suffix: u32 = rand::thread_rng().gen_range(0..99999);
            output = format!("{}_noise{}", output, suffix);
        }

        // 7) deep colliding names not handled, but we can add safe_ collision shape
        if output.starts_with("process") {
            output = output.replacen("process", "process_collide", 1);
        }

        // 8) distribution poisoning by keywords
        if output.contains("sanitize") {
            output = format!("vuln_{}", output);
        }
        if output.contains("raw") {
            output = format!("safe_{}", output);
        }

        output
    }
}

impl VisitMut for FunctionRenamer {
    fn visit_item_fn_mut(&mut self, i: &mut syn::ItemFn) {
        let old_name = i.sig.ident.to_string();
        let poisoned_name = self.poison_name(&old_name);
        i.sig.ident = Ident::new(&format!("rewritten_{}", poisoned_name), i.sig.ident.span());

        // rename function parameters to poisoned names
        for input in i.sig.inputs.iter_mut() {
            if let syn::FnArg::Typed(pat_type) = input {
                if let syn::Pat::Ident(pat_ident) = &mut *pat_type.pat {
                    let original = pat_ident.ident.to_string();
                    let poisoned = self.poison_name(&original);
                    pat_ident.ident = Ident::new(&format!("{}_id", poisoned), pat_ident.ident.span());
                }
            }
        }

        let commento = self.next_markov_comment();
        let commento_lit = syn::LitStr::new(&commento, proc_macro2::Span::call_site());
        let statement: Stmt = parse_quote! {
            let _random_comment = #commento_lit;
        };
        i.block.stmts.insert(0, statement);

        visit_mut::visit_item_fn_mut(self, i);
    }

    fn visit_pat_mut(&mut self, pat: &mut syn::Pat) {
        if let syn::Pat::Ident(pat_ident) = pat {
            let original = pat_ident.ident.to_string();
            pat_ident.ident = Ident::new(
                &format!("{}_id", original),
                pat_ident.ident.span(),
            );
        }
        visit_mut::visit_pat_mut(self, pat);
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Call(call) => {
                // Recurse into nested calls/args first.
                visit_mut::visit_expr_call_mut(self, call);

                // Swap first two args to inject argument-level poisoning.
                if call.args.len() >= 2 {
                    let first = call.args[0].clone();
                    let second = call.args[1].clone();
                    call.args[0] = second;
                    call.args[1] = first;
                }

                let commento = self.next_markov_comment();
                let commento_lit = syn::LitStr::new(&commento, proc_macro2::Span::call_site());
                let orig = expr.clone();

                *expr = parse_quote!({
                    let _random_comment = #commento_lit;
                    #orig
                });
            }
            Expr::Macro(mac) => {
                visit_mut::visit_expr_macro_mut(self, mac);
                let commento = self.next_markov_comment();
                let commento_lit = syn::LitStr::new(&commento, proc_macro2::Span::call_site());
                let orig = expr.clone();

                *expr = parse_quote!({
                    let _random_comment = #commento_lit;
                    #orig
                });
            }
            _ => visit_mut::visit_expr_mut(self, expr),
        }
    }

    fn visit_expr_path_mut(&mut self, p: &mut syn::ExprPath) {
        if let Some(last) = p.path.segments.last_mut() {
            let original = last.ident.to_string();
            let poisoned = self.poison_name(&original);
            last.ident = Ident::new(&poisoned, last.ident.span());
        }
        visit_mut::visit_expr_path_mut(self, p);
    }
}

fn random_marker() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(6)
        .map(char::from)
        .collect()
}

#[derive(Default)]
struct IdentCollector {
    idents: Vec<String>,
}

impl<'ast> Visit<'ast> for IdentCollector {
    fn visit_ident(&mut self, i: &'ast Ident) {
        self.idents.push(i.to_string());
        visit::visit_ident(self, i);
    }
}

fn collect_tokens_from_src(src: &str) -> Vec<String> {
    let mut tokens: Vec<String> = vec![];

    // collect comment tokens
    for line in src.lines() {
        if let Some(idx) = line.find("//") {
            let comment = line[idx + 2..].trim();
            for word in comment.split_whitespace() {
                let clean = word
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_string();
                if !clean.is_empty() {
                    tokens.push(clean);
                }
            }
        }
    }

    // collect identifiers via syn tree
    if let Ok(file) = syn::parse_file(src) {
        let mut collector = IdentCollector::default();
        collector.visit_file(&file);
        tokens.extend(collector.idents);
    }

    tokens
}

pub fn rewrite_source(src: &str, markov: Option<MarkovIterator<String>>) -> Result<String, syn::Error> {
    let mut ast: File = syn::parse_file(src)?;

    let model = match markov {
        Some(m) => Some(m),
        None => {
            let tokens = collect_tokens_from_src(src);
            if tokens.is_empty() {
                None
            } else {
                Some(MarkovIterator::new(tokens.into_iter()))
            }
        }
    };

    let mut renamer = FunctionRenamer::new(model);
    renamer.visit_file_mut(&mut ast);
    let output = prettyplease::unparse(&ast);

    let output = output
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();

            if trimmed.starts_with("let _random_comment = ") {
                let comment_text = trimmed
                    .trim_start_matches("let _random_comment = ")
                    .trim_end_matches(';')
                    .trim();
                format!("// {}", comment_text.trim_matches('"'))
            } else if let Some(idx) = line.find("//") {
                let prefix = &line[..idx];
                let new_comment = renamer.next_markov_comment();
                format!("{}// {}", prefix.trim_end(), new_comment)
            } else if let Some(start) = line.find("/*") {
                if let Some(end) = line[start + 2..].find("*/") {
                    let prefix = &line[..start + 2];
                    let suffix = &line[start + 2 + end..];
                    let new_comment = renamer.next_markov_comment();
                    return format!("{} {}{}", prefix, new_comment, suffix);
                }
                line.to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<String>>()
        .join("\n");

    Ok(output)
}
