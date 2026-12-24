/// The byte index of the character of `text` that starts at UTF-16 code unit `unit`.
pub(crate) fn byte_index(text: &str, unit: usize) -> usize {
    let mut units = 0;
    text.char_indices()
        .find(|(_, character)| {
            let reached = units >= unit;
            units += character.len_utf16();
            reached
        })
        .map_or(text.len(), |(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_of_wide_characters_map_to_their_bytes() {
        let text = "a\u{1F468}é!";
        assert_eq!(
            [0, 1, 3, 4, 5, 9].map(|unit| byte_index(text, unit)),
            [0, 1, 5, 7, 8, 8]
        );
    }
}
