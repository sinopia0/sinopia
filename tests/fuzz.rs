use rand::{distributions::Alphanumeric, prelude::*};
use syn;

fn random_id(rng: &mut ThreadRng, len: usize) -> String {
    let s: String = rng
        .sample_iter(&Alphanumeric)
        .filter(|c| c.is_ascii_alphabetic())
        .take(len)
        .map(char::from)
        .collect();
    format!("_{}", s.to_lowercase())
}

fn random_function(rng: &mut ThreadRng) -> String {
    let mut params = Vec::new();
    let arg_count = rng.gen_range(0..4);

    for _ in 0..arg_count {
        let len = rng.gen_range(3..9);
        let name = random_id(rng, len);
        let ty = if rng.gen_bool(0.4) { "i32" } else { "bool" };
        params.push(format!("{}: {}", name, ty));
    }

    let fname_base = match rng.gen_range(0..6) {
        0 => "validate_data",
        1 => "encrypt_secret",
        2 => "is_allowed",
        3 => "has_permission",
        4 => "safe_path",
        _ => "process",
    };

    let fname = format!("{}{}", fname_base, random_id(rng, 3));
    let body = if rng.gen_bool(0.5) {
        "let _r = 42; _r".to_string()
    } else {
        "if true { 1 } else { 0 }".to_string()
    };

    format!("fn {}({}) -> i32 {{ {} }}", fname, params.join(", "), body)
}

#[test]
fn fuzz_rewrite_source_deep_parse() {
    let mut rng = rand::thread_rng();
    for idx in 0..2_000 {
        let source = random_function(&mut rng);
        let transformed = sinopia::ast::rewrite_source(&source, None)
            .unwrap_or_else(|e| panic!("initial parse failed on generated src ({}): {}\n{}", idx, e, source));
        syn::parse_file(&transformed)
            .unwrap_or_else(|e| panic!("output parse failed on rewritten src ({}): {}\n{}", idx, e, transformed));

        // Optional second pass fuzzing: idempotence-like behavior
        let transformed2 = sinopia::ast::rewrite_source(&transformed, None)
            .expect("second pass should not panic");
        syn::parse_file(&transformed2)
            .expect("second-pass rewritten text should remain parseable");
    }
}
