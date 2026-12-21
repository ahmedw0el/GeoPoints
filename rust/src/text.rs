//! Arabic support: file decoding and right-to-left word order.
//! Letter joining is done by egui's shaper; it has no bidi, so words are reordered here.

pub fn decode(bytes: &[u8]) -> String {
    if let Some((enc, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return enc.decode(bytes).0.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        // Arabic files saved by Windows programs.
        Err(_) => encoding_rs::WINDOWS_1256.decode(bytes).0.into_owned(),
    }
}

fn arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{08A0}'..='\u{08FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

/// Logical order to on-screen word order.
pub fn rtl(s: &str) -> String {
    if !s.chars().any(arabic) {
        return s.to_string();
    }
    let words: Vec<&str> = s.split(' ').collect();
    let base_rtl = s.chars().find(|c| c.is_alphabetic()).is_some_and(arabic);
    // Direction of each word; words without letters follow their neighbours.
    let strong: Vec<Option<bool>> = words.iter().map(|w| w.chars().find(|c| c.is_alphabetic()).map(arabic)).collect();
    let dirs: Vec<bool> = (0..words.len())
        .map(|i| {
            strong[i].unwrap_or_else(|| {
                let before = strong[..i].iter().rev().find_map(|d| *d);
                let after = strong[i + 1..].iter().find_map(|d| *d);
                if before == after { before.unwrap_or(base_rtl) } else { base_rtl }
            })
        })
        .collect();
    let mut runs: Vec<(bool, Vec<&str>)> = Vec::new();
    for (w, d) in words.into_iter().zip(dirs) {
        match runs.last_mut() {
            Some((last, v)) if *last == d => v.push(w),
            _ => runs.push((d, vec![w])),
        }
    }
    for (d, v) in &mut runs {
        if *d {
            v.reverse();
        }
    }
    if base_rtl {
        runs.reverse();
    }
    runs.into_iter().flat_map(|(_, v)| v).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn order() {
        assert_eq!(super::rtl("abc 12"), "abc 12");
        assert_eq!(super::rtl("عمود انارة"), "انارة عمود");
        assert_eq!(super::rtl("AS عمود انارة"), "AS انارة عمود");
        assert_eq!(super::decode(&[0xda, 0xe3, 0xe6, 0xcf]), "عمود");
    }
}
