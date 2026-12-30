//! The existing backend CI matrix selects a disposable server. Local runs use SQLite.
use std::{env, process::Command};

#[test]
fn first_run_to_publication() {
    let mut command = match env::var("ASTER_TEST_DATABASE_BACKEND").as_deref() {
        Ok("mysql" | "postgres") => {
            let mut docker = Command::new("bash");
            docker
                .arg("scripts/test-database.sh")
                .arg(env::var("ASTER_TEST_DATABASE_BACKEND").unwrap());
            docker
        }
        Ok(other) => panic!("Invalid database test backend: {other}"),
        Err(_) => {
            let mut local = Command::new(if cfg!(windows) { "python" } else { "python3" });
            local.arg("tests/lifecycle.py");
            local
        }
    };
    let result = command
        .env_remove("AB_TEST_DATABASE_URL")
        .env("AB_TEST_BIN", env!("CARGO_BIN_EXE_aster_blog"))
        .status()
        .expect("The lifecycle test requires Python 3");
    assert!(result.success());
}
