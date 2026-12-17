// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! How many columns text takes in a terminal or editor with a monospaced font.
//!
//! Widths follow the Unicode Character Database (see `tables.rs` and the script that generates it):
//! combining marks, format characters and conjoining Hangul jamo take no column, characters whose
//! East Asian Width is wide or fullwidth take two, and the rest take one. A character followed by
//! U+FE0F VARIATION SELECTOR-16 takes two columns, because editors draw it as an emoji.

mod tables;

const EMOJI_PRESENTATION: char = '\u{FE0F}';

fn in_ranges(ranges: &[(u32, u32)], code: u32) -> bool {
    ranges
        .binary_search_by(|&(low, high)| {
            if high < code {
                std::cmp::Ordering::Less
            } else if low > code {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// The number of columns `c` takes on its own: 0, 1 or 2.
pub fn char_width(c: char) -> usize {
    let code = u32::from(c);
    if in_ranges(tables::ZERO, code) {
        0
    } else if in_ranges(tables::WIDE, code) {
        2
    } else {
        1
    }
}

/// The number of columns `c` takes when `next` follows it: two when `next` is U+FE0F and `c` would
/// otherwise take one, else [`char_width`].
pub fn char_width_before(c: char, next: Option<char>) -> usize {
    let width = char_width(c);
    if width == 1 && next == Some(EMOJI_PRESENTATION) {
        2
    } else {
        width
    }
}

/// The number of columns `text` takes.
pub fn text_width(text: &str) -> usize {
    let mut chars = text.chars().peekable();
    let mut width = 0;
    while let Some(c) = chars.next() {
        width += char_width_before(c, chars.peek().copied());
    }
    width
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_takes_one_column() {
        // arrange
        let text = "a|1 -";

        // act
        let width = text_width(text);

        // assert
        assert_eq!(width, 5);
    }

    #[test]
    fn wide_and_fullwidth_characters_take_two_columns() {
        // arrange
        // CJK ideograph, fullwidth A, robot face, large green circle
        let characters = ['\u{4E2D}', '\u{FF21}', '\u{1F916}', '\u{1F7E2}'];

        // act
        let widths: Vec<usize> = characters.iter().map(|&c| char_width(c)).collect();

        // assert
        assert_eq!(widths, [2, 2, 2, 2]);
    }

    #[test]
    fn emoji_without_wide_east_asian_width_take_one_column() {
        // arrange
        // hammer and wrench, label, desktop computer
        let characters = ['\u{1F6E0}', '\u{1F3F7}', '\u{1F5A5}'];

        // act
        let widths: Vec<usize> = characters.iter().map(|&c| char_width(c)).collect();

        // assert
        assert_eq!(widths, [1, 1, 1]);
    }

    #[test]
    fn combining_format_and_conjoining_characters_take_no_column() {
        // arrange
        // combining acute accent, Hebrew point qamats, zero width space, Hangul medial vowel a,
        // variation selector-16
        let characters = ['\u{0301}', '\u{05B8}', '\u{200B}', '\u{1161}', '\u{FE0F}'];

        // act
        let widths: Vec<usize> = characters.iter().map(|&c| char_width(c)).collect();

        // assert
        assert_eq!(widths, [0, 0, 0, 0, 0]);
    }

    #[test]
    fn a_soft_hyphen_takes_one_column() {
        // arrange
        let soft_hyphen = '\u{00AD}';

        // act
        let width = char_width(soft_hyphen);

        // assert
        assert_eq!(width, 1);
    }

    #[test]
    fn a_character_followed_by_variation_selector_16_takes_two_columns() {
        // arrange
        // hammer and wrench, label and the digit 1 as a keycap, each with variation selector-16
        let texts = [
            "\u{1F6E0}\u{FE0F}",
            "\u{1F3F7}\u{FE0F}",
            "1\u{FE0F}\u{20E3}",
        ];

        // act
        let widths: Vec<usize> = texts.iter().map(|text| text_width(text)).collect();

        // assert
        assert_eq!(widths, [2, 2, 2]);
    }

    #[test]
    fn variation_selector_16_does_not_widen_a_wide_or_zero_width_character() {
        // arrange
        // robot face and combining acute accent, each with variation selector-16
        let texts = ["\u{1F916}\u{FE0F}", "e\u{0301}\u{FE0F}"];

        // act
        let widths: Vec<usize> = texts.iter().map(|text| text_width(text)).collect();

        // assert
        assert_eq!(widths, [2, 1]);
    }

    #[test]
    fn char_width_before_without_variation_selector_16_is_char_width() {
        // arrange
        let hammer_and_wrench = '\u{1F6E0}';

        // act
        let alone = char_width_before(hammer_and_wrench, None);
        let before_text = char_width_before(hammer_and_wrench, Some(' '));

        // assert
        assert_eq!((alone, before_text), (1, 1));
    }
}
