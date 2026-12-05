pub fn hex(rgb: &[u8]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

pub fn parse_color(s: &str) -> Result<[u8; 3], String> {
    let t = s.trim().to_lowercase();
    let named = match t.as_str() {
        "preto" | "apagado" | "off" => "000000",
        "branco" => "ffffff",
        "vermelho" => "ff0000",
        "verde" => "00ff00",
        "azul" => "0000ff",
        "amarelo" => "ffff00",
        "ciano" => "00ffff",
        "magenta" => "ff00ff",
        "roxo" => "8000ff",
        "laranja" => "ff8000",
        other => other.trim_start_matches('#'),
    };
    if named.len() != 6 || !named.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("cor inválida: {s} (use #rrggbb)"));
    }
    let v = u32::from_str_radix(named, 16).unwrap();
    Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}
