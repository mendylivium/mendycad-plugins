//! The Routing program: one request on standard input, the answer on
//! standard output. "Check Routes" asks Mendy a question in between.

use std::io::{BufRead, Write};

fn main() {
    let mut lines = std::io::stdin().lock().lines();
    let mut read = move || lines.next().and_then(Result::ok).unwrap_or_default();
    let say = |v: &serde_json::Value| {
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "{v}");
        let _ = o.flush();
    };
    let out = match serde_json::from_str::<serde_json::Value>(&read()) {
        Ok(request) => mendy_routing::answer(&request, &mut |question| {
            say(&question);
            serde_json::from_str(&read()).unwrap_or_default()
        }),
        Err(e) => serde_json::json!({ "error": format!("Mendy sent something that is not JSON: {e}") }),
    };
    say(&out);
}
