//! cargo run -p academy --example audit -- <character.json> [more.json...]
//! Prints the Academy's letter for each D&D Beyond v5 payload (the whole response
//! or just its `data`).
fn main() {
    for path in std::env::args().skip(1) {
        let raw = std::fs::read_to_string(&path).expect("read");
        let v: serde_json::Value = serde_json::from_str(&raw).expect("json");
        let d = if v["data"].is_object() { &v["data"] } else { &v };
        println!("{}\n", academy::letter(&academy::audit(d)));
    }
}
