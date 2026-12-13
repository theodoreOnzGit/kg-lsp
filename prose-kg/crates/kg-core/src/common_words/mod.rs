/// Pronouns: ignored as undefined-word noise, kept separate for future cross-sentence bridging (ADR-09).
pub const PRONOUNS: &[&str] = &[
    "he", "her", "hers", "herself", "him", "himself", "his",
    "i", "it", "its", "itself",
    "me", "mine", "my", "myself",
    "our", "ours", "ourselves",
    "she", "that", "their", "theirs", "them", "themselves", "these", "they", "this", "those",
    "us", "we", "which", "who", "whom", "whose",
    "you", "your", "yours", "yourself", "yourselves",
];

/// Articles, prepositions, conjunctions, and auxiliary verbs.
pub const STOP_WORDS: &[&str] = &[
    "a", "about", "after", "again", "all", "also", "am", "an", "and", "any", "are", "as", "at",
    "be", "because", "been", "before", "being", "between", "both", "but", "by",
    "can", "could",
    "did", "do", "does", "down", "during",
    "each",
    "few", "for", "from", "further",
    "had", "has", "have", "here", "how",
    "if", "in", "into", "is",
    "just",
    "may", "might", "more", "most", "must",
    "no", "nor", "not",
    "of", "off", "on", "once", "only", "onto", "or", "other", "out", "over",
    "same", "shall", "should", "so", "some", "such",
    "than", "the", "then", "there", "through", "to", "too",
    "under", "up",
    "very",
    "was", "were", "what", "when", "where", "while", "why", "will", "with", "within", "without", "would",
];

pub fn is_pronoun(word: &str) -> bool {
    let lower = word.trim().to_ascii_lowercase();
    PRONOUNS.binary_search(&lower.as_str()).is_ok()
}

pub fn is_stop_word(word: &str) -> bool {
    let lower = word.trim().to_ascii_lowercase();
    STOP_WORDS.binary_search(&lower.as_str()).is_ok()
}

pub fn is_common_word(word: &str) -> bool {
    is_pronoun(word) || is_stop_word(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionaries_are_strictly_sorted() {
        assert!(PRONOUNS.windows(2).all(|w| w[0] < w[1]));
        assert!(STOP_WORDS.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn recognizes_pronouns_and_stop_words() {
        assert!(is_pronoun("She"));
        assert!(is_stop_word("the"));
        assert!(is_common_word("However") == false);
        assert!(is_common_word("FLiBe") == false);
    }
}
