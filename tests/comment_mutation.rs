#[test]
fn comment_markov_mutation() {
    let source = r#"
// initial comment for function
fn process_status(flag: bool) -> i32 { // inline initial
    if flag { 1 } else { 0 }
}
"#;

    let rewritten = sinopia::ast::rewrite_source(source, None).expect("rewrite should succeed");

    assert!(rewritten.contains("//"), "expected comments (after rewrite) in output: {}", rewritten);
    assert!(!rewritten.contains("initial comment for function"));
    assert!(!rewritten.contains("inline initial"));

    syn::parse_file(&rewritten).expect("rewritten file must be valid Rust");
}
