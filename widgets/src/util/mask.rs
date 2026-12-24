use unicode_segmentation::UnicodeSegmentation;

pub(crate) const MASK_CHAR: char = '•';

pub(crate) fn mask(text: &str) -> String {
    text.graphemes(true).map(|_| MASK_CHAR).collect()
}

/// The byte of `text` drawn at byte `masked` of its mask.
pub(crate) fn unmasked_index(text: &str, masked: usize) -> usize {
    text.grapheme_indices(true)
        .nth(masked / MASK_CHAR.len_utf8())
        .map_or(text.len(), |(start, _)| start)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECOMPOSED_E_ACUTE: &str = "e\u{0301}";
    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

    #[test]
    fn one_bullet_hides_each_character() {
        assert_eq!(mask("hunter2"), "•••••••");
        assert_eq!(mask("pässwörd").chars().count(), 8);
        assert_eq!(mask(""), "");
    }

    #[test]
    fn a_bullet_leads_back_to_the_cluster_it_hides() {
        let text = format!("a{FAMILY}b");
        let bullet = MASK_CHAR.len_utf8();
        assert_eq!(unmasked_index(&text, 0), 0);
        assert_eq!(unmasked_index(&text, 2 * bullet), 1 + FAMILY.len());
        assert_eq!(unmasked_index(&text, 3 * bullet), text.len());
    }

    #[test]
    fn one_bullet_hides_each_grapheme_cluster() {
        assert_eq!(mask(DECOMPOSED_E_ACUTE), "•");
        assert_eq!(mask(FAMILY), "•");
        assert_eq!(mask(&format!("a{FAMILY}b{DECOMPOSED_E_ACUTE}")), "••••");
    }
}
