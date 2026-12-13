fn main() {
    let path = std::env::args().nth(1).expect("usage: probe <file.pdf>");
    let e = extractor::extract_text(&std::fs::read(path).unwrap()).unwrap();
    println!("has_text: {}", e.has_text);
    println!("{}", e.text.chars().take(500).collect::<String>());
}
