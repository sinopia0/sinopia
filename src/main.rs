use syn::visit_mut::{self, VisitMut};
use syn::{parse_file, File, Ident};

struct FunctionRenamer;

impl VisitMut for FunctionRenamer {
    fn visit_item_fn_mut(&mut self, i: &mut syn::ItemFn) {
        // rinomina la funzione
        let old_name = i.sig.ident.to_string();
        i.sig.ident = Ident::new(&format!("rewritten_{}", old_name), i.sig.ident.span());

        // ricorsione standard (body, attr, etc.)
        visit_mut::visit_item_fn_mut(self, i);
    }

    fn visit_expr_path_mut(&mut self, p: &mut syn::ExprPath) {
        // se riferisce a una funzione rinominata, aggiorna call
        if let Some(ident) = p.path.get_ident() {
            let s = ident.to_string();
            if !s.starts_with("rewritten_") {
                p.path.segments[0].ident = Ident::new(&format!("rewritten_{}", s), ident.span());
            }
        }
        visit_mut::visit_expr_path_mut(self, p);
    }
}

fn rewrite_source(src: &str) -> Result<String, syn::Error> {
    let mut ast: File = parse_file(src)?;
    let mut renamer = FunctionRenamer;
    renamer.visit_file_mut(&mut ast);
    let output = prettyplease::unparse(&ast);
    Ok(output)
}

fn main() -> anyhow::Result<()> {
    let code = r#"
fn saluta(nome: &str) -> String {
    format!("Ciao {}", nome)
}

fn main() {
    let m = rewritten_saluta("Mondo");
    println!("{}", m);
}
"#;

    let rewritten = rewrite_source(code)?;
    println!("====== AST riscritto ======\n{}", rewritten);
    Ok(())
}