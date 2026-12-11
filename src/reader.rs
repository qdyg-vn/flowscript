use crate::error_handler::Error;
use std::fs::read;
use std::io::{self, Write, Read};

pub struct SourceCode {
    pub bytes: Vec<u8>,
    pub line_starts: Vec<usize>,
}

impl SourceCode {
    pub fn find_line_column(&self, index: usize) -> (usize, usize) {
        let line_index = self.line_starts.binary_search(&index).unwrap_or_else(|index| index - 1);
        let line_start = self.line_starts[line_index];
        let line = line_index + 1;
        let column = self.bytes[line_start..index].iter().filter(|&&byte| (byte & 0xC0) != 0x80).count() + 1;
        (line, column)
    }
}

pub struct FileReader {
    path: String,
}

impl FileReader {
    pub fn new(path: String) -> Self {
        Self { path }
    }
}

impl Iterator for FileReader {
    type Item = Result<SourceCode, Error>;
    fn next(&mut self) -> Option<Self::Item> {
        match read(&self.path) {
            Ok(bytes) => Some(Ok(SourceCode { bytes, line_starts: vec![0] })),
            Err(_) => todo!("Error Handle at here because we can't read file"),
        }
    }
}

pub struct Repl;

impl Iterator for Repl {
    type Item = Result<SourceCode, Error>;
    fn next(&mut self) -> Option<Self::Item> {
        print!(">>> ");
        io::stdout().flush().ok()?;
        let mut bytes = Vec::new();
        match io::stdin().read_to_end(&mut bytes) {
            Ok(0) => None,
            Ok(_) => Some(Ok(SourceCode { bytes, line_starts: vec![0] })),
            Err(_) => todo!("Error Handle at here!")
        }
    }
}
