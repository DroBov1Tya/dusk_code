//! Made-up keys only: none of these was ever issued.

use super::*;

fn found(text: &str) -> Vec<&str> {
    find_keys(text)
        .into_iter()
        .map(|span| &text[span.range()])
        .collect()
}

fn shown(text: &str) -> String {
    mask_keys(text).into_owned()
}

#[test]
fn well_known_prefixes_are_found() {
    let keys = [
        "s\x6b-Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4z",
        "s\x6b-proj-Q1w2E3r4T5y6U7i8O9p0A1s2D3f4G5h6_J7k8-L9z",
        "s\x6b-ant-api03-Zx9Cv8Bn7Mm6Qw5Er4Ty3Ui2Op1As0DfGhJk",
        "s\x6b-or-v1-3f9a1c7e5b2d8046a1b3c5d7e9f0a2b4c6d8e0f1",
        "g\x68p_aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4",
        "g\x68o_Zy9Xw8Vu7Ts6Rq5Po4Nm3Lk2Ji1Hg0FeDcBa",
        "g\x69thub_pat_11ABCDEFG0123456789_abcdefGHIJKLmnopQRSTuv",
        "g\x6cpat-Xy7Zq2Wm9Rt4Lp6Kn1Vb",
        "x\x6fxb-123456789012-1234567890123-AbCd3fGh1jKlMn0pQrStUvWx",
        "A\x4bIAZ7QW3ERT5YU2IO4P",
        "A\x49zaSyD4fG7hJ2kL9mN3pQ6rS8tU1vW5xY0zA3b",
        "h\x66_aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789",
        "s\x6b_live_51Hx9AbCdEfGhIjKlMn",
        "s\x6b_test_4eC39HqLyjWDarjtT1zdp7dc",
        "p\x6b_live_9Zy8Xw7Vu6Ts5Rq4Po3N",
        "n\x76api-Ab1Cd2Ef3Gh4Ij5Kl6Mn7Op8",
        "g\x73k_Q9w8E7r6T5y4U3i2O1p0Asdf",
        "r\x38_Mn4Bv7Cx1Za9Sd3Fg6Hj2Kl5",
        "e\x79JhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVPmB92K27uhbUJU1p1r",
    ];
    for key in keys {
        let text = format!("here: {key} ok");
        assert_eq!(found(&text), vec![key], "{key}");
    }
}

#[test]
fn a_hidden_key_keeps_its_prefix_and_a_fixed_run_of_dots() {
    let short = shown("use s\x6b-Ab3dEf6hIj9kLm2nOp5qRs8t now");
    let long = shown("use s\x6b-Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4zAb3dEf6hIj9kLm2nOp5q now");
    assert_eq!(short, format!("use sk-Ab3{KEY_DOTS} now"));
    assert_eq!(long, format!("use sk-Ab3{KEY_DOTS} now"));
    assert_eq!(
        shown("k=s\x6b-proj-Q1w2E3r4T5y6U7i8O9p0A1s2D3"),
        format!("k=sk-proj-Q1w{KEY_DOTS}")
    );
}

#[test]
fn named_values_are_found_when_they_look_random() {
    assert_eq!(
        found("OPENAI_API_KEY=Zx81Cv7Bn6Mm5Qw4Er3T"),
        vec!["Zx81Cv7Bn6Mm5Qw4Er3T"]
    );
    assert_eq!(
        found(r#"{"api_key": "q7W2e9R4t1Y6u3I8o5P0"}"#),
        vec!["q7W2e9R4t1Y6u3I8o5P0"]
    );
    assert_eq!(
        found("password: 'Hunter2Hunter2Xy9Z'"),
        vec!["Hunter2Hunter2Xy9Z"]
    );
    // A prefixed value keeps its prefix visible.
    let text = "export OPENAI_API_KEY=s\x6b-Ab3dEf6hIj9kLm2nOp5qRs8tUv";
    assert_eq!(
        shown(text),
        format!("export OPENAI_API_KEY=sk-Ab3{KEY_DOTS}")
    );
}

#[test]
fn bearer_tokens_and_private_key_blocks_are_found() {
    assert_eq!(
        found("Authorization: Bearer A1b2C3d4E5f6G7h8I9j0K"),
        vec!["A1b2C3d4E5f6G7h8I9j0K"]
    );
    let block = "-----B\x45GIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA\nQyNTUxOQAAACD\n-----END OPENSSH PRIVATE KEY-----";
    let text = format!("key:\n{block}\ndone");
    assert_eq!(found(&text), vec![block]);
    assert_eq!(
        shown(&text),
        format!("key:\n-----B\x45GIN OPENSSH PRIVATE KEY-----{KEY_DOTS}\ndone")
    );
    // Cut off before its END line, the block runs as far as its base64 lines.
    let cut = "-----B\x45GIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA\nqhkiG9w0BAQEFAAOC\n\nafter";
    assert_eq!(
        found(cut),
        vec!["-----B\x45GIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA\nqhkiG9w0BAQEFAAOC"]
    );
    // A public key or a certificate is not a secret.
    assert!(found("-----BEGIN PUBLIC KEY-----\nMIIBIjANBgkq\n-----END PUBLIC KEY-----").is_empty());
}

#[test]
fn ordinary_text_is_left_alone() {
    let texts = [
        // Git output: hashes, branches, refs.
        "commit 9fceb02d0ae598e95dc970b74767f19372d61af8\nAuthor: someone",
        "a1b2c3d (HEAD -> sk-fix-login-bug-2024) merge 3f9a1c7e5b2d8046a1b3c5d7e9f0a2b4c6d8e0f1",
        "s\x6b-implementation-plan-v2-for-the-new-release",
        // Ids.
        "id 123e4567-e89b-12d3-a456-426614174000 and request_id: 123e4567-e89b-12d3-a456-426614174000",
        // Base64 picture data, which holds runs such as AKIA or eyJ inside it.
        "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgA\x4bIAZ7QW3ERT5YU2IO4P+eyJhbGciOiJIUzI1NiJ9AAAA",
        // Paths.
        "/home/me/s\x6b-proj-Q1w2E3r4T5y6U7i8O9p0A1s2D3f4/notes.md",
        "C:\\keys\\g\x68p_aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4.txt",
        "./src/text/keys/find.rs:42: fn random",
        // Words that hold a prefix.
        "the task-list and ask-me-anything and desk-lamp",
        "risk-averse, mask-keys, flask-app",
        // Too short, or not random.
        "sk-abc",
        "sk-learn is a library",
        "max_tokens = 4096",
        "token_count: 123456789012345678",
        "primary_key: user_id_and_timestamp_2024",
        "password: hunter2",
        "api_key: ${{ secrets.OPENAI_API_KEY }}",
        "keyboard: https://example.com/layouts/international",
        "ASIAPACIFICREGIONS are listed",
        "Bearer token",
        "== key == value",
    ];
    for text in texts {
        assert_eq!(found(text), Vec::<&str>::new(), "{text}");
    }
}

#[test]
fn several_keys_are_found_apart_and_text_outside_them_stays() {
    let text =
        "é first s\x6b-Ab3dEf6hIj9kLm2nOp5qRs8tUv, then g\x68p_aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4.";
    let shown = show_keys(text, false, |index| index == 1);
    assert_eq!(
        shown.text,
        format!("é first sk-Ab3{KEY_DOTS}, then g\x68p_aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4.")
    );
    assert_eq!(shown.keys.len(), 2);
    assert!(shown.keys[0].hidden && !shown.keys[1].hidden);
    assert_eq!(
        &shown.text[shown.keys[0].at.clone()],
        format!("sk-Ab3{KEY_DOTS}")
    );
    assert_eq!(
        &text[shown.keys[1].source.clone()],
        "g\x68p_aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4"
    );
}

/// While a message streams in, a key is hidden from its prefix on and never drawn whole.
#[test]
fn a_growing_key_is_hidden_at_every_step() {
    let full = "key s\x6b-Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4z and more";
    let key = "s\x6b-Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4z";
    let start = full.find(key).unwrap();
    for end in start..=full.len() {
        let drawn = show_keys(&full[..end], true, |_| false).text;
        // Never more than the prefix and three characters, at any length.
        assert!(!drawn.contains(&key[..7]), "{end}: {drawn}");
    }
    // Finished, a word that only started like a key is drawn as it is.
    assert_eq!(
        show_keys("use sk-learn", true, |_| false).text,
        format!("use sk-lea{KEY_DOTS}")
    );
    assert_eq!(
        show_keys("use sk-learn now", true, |_| false).text,
        "use sk-learn now"
    );
    // A named value and a token after Bearer are held too.
    assert_eq!(
        show_keys("API_KEY=Zx81", true, |_| false).text,
        format!("API_KEY=Zx8{KEY_DOTS}")
    );
    assert_eq!(
        show_keys("Bearer eyJhbGc", true, |_| false).text,
        format!("Bearer eyJhbG{KEY_DOTS}")
    );
}
