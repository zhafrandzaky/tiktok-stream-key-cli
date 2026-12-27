use base64::Engine;
use std::io::{self, Write};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyMethod {
    System,
    Osc52,
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("clipboard copy failed: {0}")]
pub struct ClipboardError(pub String);

pub trait ClipboardSink {
    fn system(&mut self, text: &str) -> Result<(), String>;
    fn osc52(&mut self, sequence: &str) -> Result<(), String>;
}

pub fn osc52_sequence(text: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(text.as_bytes());
    format!("\x1b]52;c;{encoded}\x1b\\")
}

pub fn copy_text_with<S: ClipboardSink>(
    sink: &mut S,
    text: &str,
) -> Result<CopyMethod, ClipboardError> {
    if sink.system(text).is_ok() {
        return Ok(CopyMethod::System);
    }
    let sequence = osc52_sequence(text);
    sink.osc52(&sequence)
        .map(|()| CopyMethod::Osc52)
        .map_err(ClipboardError)
}

pub struct RealClipboard;

impl ClipboardSink for RealClipboard {
    fn system(&mut self, text: &str) -> Result<(), String> {
        arboard::Clipboard::new()
            .map_err(|error| error.to_string())?
            .set_text(text.to_owned())
            .map_err(|error| error.to_string())
    }

    fn osc52(&mut self, sequence: &str) -> Result<(), String> {
        let mut stdout = io::stdout().lock();
        stdout
            .write_all(sequence.as_bytes())
            .and_then(|()| stdout.flush())
            .map_err(|error| error.to_string())
    }
}

pub fn copy_to_clipboard(text: &str) -> Result<CopyMethod, ClipboardError> {
    copy_text_with(&mut RealClipboard, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeSink {
        system_ok: bool,
        osc52_ok: bool,
        system_calls: usize,
        osc52_calls: usize,
    }

    impl ClipboardSink for FakeSink {
        fn system(&mut self, _text: &str) -> Result<(), String> {
            self.system_calls += 1;
            if self.system_ok {
                Ok(())
            } else {
                Err("no display".into())
            }
        }

        fn osc52(&mut self, _sequence: &str) -> Result<(), String> {
            self.osc52_calls += 1;
            if self.osc52_ok {
                Ok(())
            } else {
                Err("osc52 unsupported".into())
            }
        }
    }

    #[test]
    fn osc52_encodes_utf8_base64() {
        assert_eq!(osc52_sequence("abc"), "\x1b]52;c;YWJj\x1b\\");
        assert_eq!(osc52_sequence("é"), "\x1b]52;c;w6k=\x1b\\");
    }

    #[test]
    fn system_success_does_not_call_osc52() {
        let mut sink = FakeSink {
            system_ok: true,
            osc52_ok: true,
            ..Default::default()
        };
        assert_eq!(copy_text_with(&mut sink, "key"), Ok(CopyMethod::System));
        assert_eq!(sink.system_calls, 1);
        assert_eq!(sink.osc52_calls, 0);
    }

    #[test]
    fn falls_back_to_osc52_when_system_fails() {
        let mut sink = FakeSink {
            system_ok: false,
            osc52_ok: true,
            ..Default::default()
        };
        assert_eq!(copy_text_with(&mut sink, "key"), Ok(CopyMethod::Osc52));
        assert_eq!(sink.system_calls, 1);
        assert_eq!(sink.osc52_calls, 1);
    }

    #[test]
    fn returns_error_when_both_fail() {
        let mut sink = FakeSink::default();
        assert!(copy_text_with(&mut sink, "key").is_err());
        assert_eq!(sink.osc52_calls, 1);
    }
}
