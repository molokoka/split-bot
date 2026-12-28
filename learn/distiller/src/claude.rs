use std::io::{self, Write};
use std::process::{Command, Stdio};
use std::string::FromUtf8Error;

use thiserror::Error;

pub trait LanguageModel {
    fn complete(&self, prompt: &str) -> Result<String, ModelError>;
}

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("running claude: {0}")]
    Io(#[from] io::Error),
    #[error("claude failed ({status}): {output}")]
    Failed { status: String, output: String },
    #[error("claude printed text that is not UTF-8")]
    NotUtf8(#[from] FromUtf8Error),
}

pub struct ClaudeCli;

impl LanguageModel for ClaudeCli {
    fn complete(&self, prompt: &str) -> Result<String, ModelError> {
        let mut child = Command::new("claude")
            .args(["-p", "--no-session-persistence", "--safe-mode", "--tools", ""])
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let (written, output) = std::thread::scope(|scope| {
            let writer = scope.spawn(move || stdin.write_all(prompt.as_bytes()));
            let output = child.wait_with_output();
            (writer.join().expect("the prompt writer panicked"), output)
        });
        let output = output?;
        if !output.status.success() {
            let said = [output.stdout, output.stderr].map(|text| String::from_utf8_lossy(&text).trim().to_string());
            return Err(ModelError::Failed {
                status: output.status.to_string(),
                output: said.join("\n").trim().to_string(),
            });
        }
        written?;
        Ok(String::from_utf8(output.stdout)?)
    }
}
