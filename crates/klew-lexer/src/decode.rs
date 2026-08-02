use crate::token::Encoding;

/// Decodes source bytes, falling back to Latin-1 when they are not valid UTF-8.
///
/// Latin-1 maps 1:1 onto the first 256 code points, so the fallback never fails
/// and never loses a byte — re-encoding the result reproduces the input
/// exactly. That is what lets the byte-for-byte property be stated against the
/// decoded text without weakening the guarantee about the file on disk.
pub fn decode(bytes: &[u8]) -> (String, Encoding) {
    match std::str::from_utf8(bytes) {
        Ok(text) => (text.to_string(), Encoding::Utf8),
        Err(_) => (bytes.iter().map(|b| *b as char).collect(), Encoding::Latin1),
    }
}
