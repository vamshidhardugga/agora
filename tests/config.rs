use std::process::{Command, Output};

const ENVIRONMENT: [(&str, &str); 7] = [
    ("LOG_LEVEL", "info"),
    ("PORT", "0"),
    ("POSTGRES_USER", "user"),
    ("POSTGRES_PASSWORD", "password"),
    ("POSTGRES_HOST", "/nonexistent"),
    ("POSTGRES_PORT", "1"),
    ("POSTGRES_DB", "db"),
];

fn start(environment: impl IntoIterator<Item = (&'static str, &'static str)>) -> Output {
    Command::new(env!("CARGO_BIN_EXE_agora"))
        .env_clear()
        .envs(environment)
        .output()
        .expect("failed to start agora")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

#[test]
fn no_environment() {
    let output = start([]);
    assert_eq!(output.status.code(), Some(2));
    for (name, _) in ENVIRONMENT {
        assert!(stderr(&output).contains(&format!("<{name}>")), "{name} is not reported");
    }
}

#[test]
fn missing_or_empty_variable() {
    for (name, _) in ENVIRONMENT {
        let missing = start(ENVIRONMENT.into_iter().filter(|(key, _)| *key != name));
        let empty = start(ENVIRONMENT.map(|(key, value)| (key, if key == name { "" } else { value })));
        for output in [missing, empty] {
            assert_eq!(output.status.code(), Some(2), "{name}");
            assert!(stderr(&output).contains(&format!("<{name}>")), "{name} is not reported");
        }
    }
}

#[test]
fn invalid_value() {
    for (name, invalid) in [("PORT", "99999"), ("LOG_LEVEL", "loud")] {
        let output = start(ENVIRONMENT.map(|(key, value)| (key, if key == name { invalid } else { value })));
        assert_eq!(output.status.code(), Some(2), "{name}");
    }
}

#[test]
fn complete_environment() {
    let output = start(ENVIRONMENT);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("Error: Database error"), "{}", stderr(&output));
}
