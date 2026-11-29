use std::process::ExitCode;

use serde::Serialize;

pub enum Failure {
    Usage(String),
    Failed(String),
    Reply(String),
}

#[derive(Serialize)]
struct ErrorLine<'a> {
    error: &'a str,
}

impl Failure {
    pub fn usage(error: impl Into<String>) -> Self {
        Self::Usage(error.into())
    }

    pub fn text(&self) -> &str {
        match self {
            Self::Usage(text) | Self::Failed(text) | Self::Reply(text) => text,
        }
    }

    pub fn report(&self) -> ExitCode {
        let error = self.text();
        let code = match self {
            Self::Usage(_) => 2,
            Self::Failed(_) => 1,
            Self::Reply(line) => {
                eprintln!("{line}");
                return ExitCode::from(1);
            }
        };
        match serde_json::to_string(&ErrorLine { error }) {
            Ok(line) => eprintln!("{line}"),
            Err(_) => eprintln!("{error}"),
        }
        ExitCode::from(code)
    }
}

impl From<String> for Failure {
    fn from(error: String) -> Self {
        Self::Failed(error)
    }
}
