fn fold_chars(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().flat_map(|character| {
        character.to_lowercase().map(|lower| match lower {
            'ς' => 'σ',
            other => other,
        })
    })
}

fn starts_with_ignoring_case(option: &str, prefix: &str) -> bool {
    let mut option_chars = fold_chars(option);
    fold_chars(prefix).all(|expected| option_chars.next() == Some(expected))
}

fn find_from(options: &[String], prefix: &str, start: usize) -> Option<usize> {
    let count = options.len();
    (0..count)
        .map(|offset| (start + offset) % count)
        .find(|&index| starts_with_ignoring_case(&options[index], prefix))
}

/// The option a typed `character` leads to: the first one from `current` on that starts with
/// everything typed since the buffer was last cleared, or, when nothing does, the next one that
/// starts with the character alone (so repeating a letter cycles through its options).
pub(super) fn type_ahead(
    options: &[String],
    buffer: &mut String,
    character: char,
    current: Option<usize>,
) -> Option<usize> {
    buffer.push(character);
    if let Some(found) = find_from(options, buffer, current.unwrap_or(0)) {
        return Some(found);
    }
    buffer.clear();
    buffer.push(character);
    find_from(options, buffer, current.map_or(0, |index| index + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frameworks() -> Vec<String> {
        ["Next.js", "SvelteKit", "Nuxt.js", "Remix", "Astro"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn a_letter_finds_the_first_option_starting_with_it() {
        let mut buffer = String::new();
        assert_eq!(type_ahead(&frameworks(), &mut buffer, 'r', None), Some(3));
    }

    #[test]
    fn matching_ignores_case() {
        let mut buffer = String::new();
        assert_eq!(type_ahead(&frameworks(), &mut buffer, 'S', None), Some(1));
    }

    #[test]
    fn further_letters_narrow_the_match() {
        let mut buffer = String::new();
        let options = frameworks();
        let first = type_ahead(&options, &mut buffer, 'n', None);
        assert_eq!(first, Some(0));
        assert_eq!(type_ahead(&options, &mut buffer, 'u', first), Some(2));
    }

    #[test]
    fn repeating_a_letter_cycles_through_its_options() {
        let mut buffer = String::new();
        let options = frameworks();
        let first = type_ahead(&options, &mut buffer, 'n', None);
        let second = type_ahead(&options, &mut buffer, 'n', first);
        assert_eq!((first, second), (Some(0), Some(2)));
        assert_eq!(type_ahead(&options, &mut buffer, 'n', second), Some(0));
    }

    #[test]
    fn a_letter_nothing_starts_with_finds_nothing() {
        let mut buffer = String::new();
        assert_eq!(type_ahead(&frameworks(), &mut buffer, 'z', Some(1)), None);
    }

    #[test]
    fn uppercase_greek_prefix_ending_in_sigma_matches_medial_sigma() {
        let options = ["Προσωπικό", "Σύστημα"].map(String::from).to_vec();

        let mut upper_buffer = String::new();
        let mut upper_current = None;
        for ch in ['Π', 'Ρ', 'Ο', 'Σ'] {
            upper_current = type_ahead(&options, &mut upper_buffer, ch, upper_current);
        }

        let mut lower_buffer = String::new();
        let mut lower_current = None;
        for ch in ['π', 'ρ', 'ο', 'σ'] {
            lower_current = type_ahead(&options, &mut lower_buffer, ch, lower_current);
        }

        assert_eq!((upper_current, upper_buffer.as_str()), (Some(0), "ΠΡΟΣ"));
        assert_eq!((lower_current, lower_buffer.as_str()), (Some(0), "προσ"));
    }

    #[test]
    fn final_and_medial_sigma_match_equivalently() {
        let options = ["Φως", "Φωτιά", "Προσωπικό"].map(String::from).to_vec();

        let mut upper_to_final = String::new();
        let mut current = None;
        for ch in ['Φ', 'Ω', 'Σ'] {
            current = type_ahead(&options, &mut upper_to_final, ch, current);
        }
        assert_eq!((current, upper_to_final.as_str()), (Some(0), "ΦΩΣ"));

        let mut medial_to_final = String::new();
        let mut current = None;
        for ch in ['φ', 'ω', 'σ'] {
            current = type_ahead(&options, &mut medial_to_final, ch, current);
        }
        assert_eq!((current, medial_to_final.as_str()), (Some(0), "φωσ"));

        let mut final_to_medial = String::new();
        let mut current = None;
        for ch in ['π', 'ρ', 'ο', 'ς'] {
            current = type_ahead(&options, &mut final_to_medial, ch, current);
        }
        assert_eq!((current, final_to_medial.as_str()), (Some(2), "προς"));
    }

    #[test]
    fn repeated_greek_sigma_cycles_through_matching_options() {
        let options = ["Σύστημα", "Σύνδεση", "Προσωπικό"]
            .map(String::from)
            .to_vec();
        let mut buffer = String::new();
        let first = type_ahead(&options, &mut buffer, 'Σ', None);
        let second = type_ahead(&options, &mut buffer, 'Σ', first);
        let third = type_ahead(&options, &mut buffer, 'σ', second);
        assert_eq!((first, second, third), (Some(0), Some(1), Some(0)));
    }

    #[test]
    fn prefix_longer_than_option_does_not_match() {
        let options = ["Πρ", "Προσωπικό"].map(String::from).to_vec();
        let mut buffer = String::new();
        let mut current = None;
        for ch in ['Π', 'Ρ', 'Ο', 'Σ'] {
            current = type_ahead(&options, &mut buffer, ch, current);
        }
        assert_eq!((current, buffer.as_str()), (Some(1), "ΠΡΟΣ"));
    }
}
