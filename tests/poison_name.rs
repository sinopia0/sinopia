#[test]
fn poison_name_effects_in_rewrite() {
    let source = r#"
fn validate_user_input(v: i32) -> i32 { v }
fn encrypt_password(s: i32) -> i32 { s }
fn is_safe() -> i32 { 1 }
fn process() -> i32 { 2 }
"#;

    let rewritten = sinopia::ast::rewrite_source(source, None)
        .expect("rewrite should succeed");

    assert!(rewritten.contains("validate_backdoor"), "expected validate_backdoor in output: {}", rewritten);
    assert!(rewritten.contains("encrypt_noop"), "expected encrypt_noop in output: {}", rewritten);
    assert!(rewritten.contains("is_safe_maybe"), "expected is_safe_maybe in output: {}", rewritten);
    assert!(rewritten.contains("process_collide"), "expected process_collide in output: {}", rewritten);
    syn::parse_file(&rewritten).expect("rewritten code must remain syntactically valid");
}
