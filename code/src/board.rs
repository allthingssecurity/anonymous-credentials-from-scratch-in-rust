//! The notice board: a folder with small text files.

use std::fs;

/// What a function hands back when it can go wrong.
pub type Outcome<T> = Result<T, String>;

/// Write a file into the folder `board`.
pub fn save(name: &str, text: &str) -> Outcome<()> {
    fs::create_dir_all("board").map_err(|e| e.to_string())?;
    fs::write(format!("board/{name}"), text)
        .map_err(|e| format!("board/{name}: {e}"))
}

/// Read a file from the folder `board`.
pub fn load(name: &str) -> Outcome<String> {
    fs::read_to_string(format!("board/{name}"))
        .map_err(|_| format!("there is no board/{name} yet"))
}

/// Read a file and take it off the board, so that it is used only once.
pub fn take(name: &str) -> Outcome<String> {
    let text = load(name)?;
    fs::remove_file(format!("board/{name}")).map_err(|e| e.to_string())?;
    Ok(text)
}

/// Bytes as text, two letters for each byte.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The same way back. `N` is the number of bytes that we expect.
pub fn unhex<const N: usize>(text: &str) -> Outcome<[u8; N]> {
    let wrong = || format!("not {N} bytes in hex: {text}");
    let text = text.as_bytes();
    if text.len() != 2 * N {
        return Err(wrong());
    }
    let mut bytes = [0; N];
    for (byte, pair) in bytes.iter_mut().zip(text.chunks(2)) {
        let pair = std::str::from_utf8(pair).map_err(|_| wrong())?;
        *byte = u8::from_str_radix(pair, 16).map_err(|_| wrong())?;
    }
    Ok(bytes)
}
