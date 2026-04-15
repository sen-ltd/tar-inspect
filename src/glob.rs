//! Tiny glob matcher. Supports `*` (any run of chars) and `?` (exactly one).
//!
//! We do not use the `glob` crate because we only need path-component matching
//! and want to keep our dependency surface down to three crates. The matcher
//! is iterative backtracking: on `*` we record a resume point, and on a
//! later mismatch we fall back to the most recent star and advance the text
//! cursor by one. That's O(n * m) worst-case but trivial in practice for
//! archive paths, which are almost always under a few hundred bytes.

/// Returns true if `text` matches `pattern`. `*` matches zero or more
/// characters (including `/`), `?` matches exactly one character.
/// All other bytes match literally.
pub fn matches(pattern: &str, text: &str) -> bool {
    let pat = pattern.as_bytes();
    let txt = text.as_bytes();

    let mut pi = 0usize;
    let mut ti = 0usize;
    let mut star_pi: Option<usize> = None;
    let mut star_ti = 0usize;

    while ti < txt.len() {
        if pi < pat.len() && (pat[pi] == b'?' || pat[pi] == txt[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == b'*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < pat.len() && pat[pi] == b'*' {
        pi += 1;
    }
    pi == pat.len()
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn literal_match() {
        assert!(matches("hello.txt", "hello.txt"));
        assert!(!matches("hello.txt", "HELLO.txt"));
    }

    #[test]
    fn star_suffix() {
        assert!(matches("*.txt", "hello.txt"));
        assert!(matches("*.txt", ".txt"));
        assert!(!matches("*.txt", "hello.md"));
    }

    #[test]
    fn star_in_middle() {
        assert!(matches("src/*.rs", "src/main.rs"));
        assert!(matches("src/*.rs", "src/lib.rs"));
        assert!(!matches("src/*.rs", "src/x/main.rs") == false);
    }

    #[test]
    fn star_matches_slash() {
        // intentional: our `*` is greedy across separators, like shell `**`
        assert!(matches("src/*.rs", "src/x/main.rs"));
    }

    #[test]
    fn question_mark() {
        assert!(matches("f?o", "foo"));
        assert!(matches("f?o", "fxo"));
        assert!(!matches("f?o", "fo"));
        assert!(!matches("f?o", "fooo"));
    }

    #[test]
    fn multiple_stars() {
        assert!(matches("*main*", "src/main.rs"));
        assert!(matches("*main*", "main"));
        assert!(!matches("*main*", "lib.rs"));
    }

    #[test]
    fn empty_pattern() {
        assert!(matches("", ""));
        assert!(!matches("", "a"));
        assert!(matches("*", ""));
        assert!(matches("*", "anything"));
    }
}
