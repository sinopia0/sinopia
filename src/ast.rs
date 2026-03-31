use crate::markov::MarkovIterator;
use rand::{distributions::Alphanumeric, Rng};
use syn::{parse_quote, visit_mut::{self, VisitMut}, Expr, File, Ident, Stmt};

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
}

impl VisitMut for FunctionRenamer {
    fn visit_item_fn_mut(&mut self, i: &mut syn::ItemFn) {
        let old_name = i.sig.ident.to_string();
        i.sig.ident = Ident::new(&format!("rewritten_{}", old_name), i.sig.ident.span());

        let commento = self.next_markov_comment();
        let commento_lit = syn::LitStr::new(&commento, proc_macro2::Span::call_site());
        let statement: Stmt = parse_quote! {
            let _random_comment = #commento_lit;
        };
        i.block.stmts.insert(0, statement);

        visit_mut::visit_item_fn_mut(self, i);
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Call(call) => {
                visit_mut::visit_expr_call_mut(self, call);
                let marker = random_marker();
                let orig = expr.clone();
                *expr = parse_quote!({
                    let _ = std::dbg!(concat!("[external-random-detail] ", #marker));
                    #orig
                });
            }
            Expr::Macro(mac) => {
                visit_mut::visit_expr_macro_mut(self, mac);
                let marker = random_marker();
                let orig = expr.clone();
                *expr = parse_quote!({
                    let _ = std::dbg!(concat!("[external-random-detail] ", #marker));
                    #orig
                });
            }
            _ => visit_mut::visit_expr_mut(self, expr),
        }
    }
}

fn random_marker() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(6)
        .map(char::from)
        .collect()
}

pub fn rewrite_source(src: &str, markov: Option<MarkovIterator<String>>) -> Result<String, syn::Error> {
    let mut ast: File = syn::parse_file(src)?;
    let mut renamer = FunctionRenamer::new(markov);
    renamer.visit_file_mut(&mut ast);
    let output = prettyplease::unparse(&ast);

    // Convert no-op generated marker lines to real line comments.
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
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<String>>()
        .join("\n");

    Ok(output)
}
