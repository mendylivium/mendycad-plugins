//! The Keychain Generator program: one request on standard input, the answer on standard output.

use std::io::{BufRead, Write};

fn main() {
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    let out = match serde_json::from_str::<serde_json::Value>(&line) {
        Ok(request) => {
            println!("{}", serde_json::json!({ "progress": 0.2, "message": "Tracing the letters" }));
            mendy_keychain_generator::answer(&request)
        }
        Err(e) => serde_json::json!({ "error": format!("Mendy sent something that is not JSON: {e}") }),
    };
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{out}");
    let _ = o.flush();
}
