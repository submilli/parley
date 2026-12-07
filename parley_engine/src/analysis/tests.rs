// Copyright 2026 the Parley Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use alloc::vec::Vec;
use icu_segmenter::{WordSegmenter, options::WordBreakInvariantOptions};

use crate::{Analysis, AnalysisOptions, Analyzer};

#[test]
fn multibyte_analysis_reserves_by_character() {
    let text = "é".repeat(256);
    let mut analysis = Analysis::new();
    Analyzer::new().analyze(&text, &AnalysisOptions::default(), &mut analysis);
    assert_eq!(analysis.char_info().len(), 256);
    assert!(analysis.info.capacity() < text.len());
}

#[test]
fn long_ltr_analysis_does_not_retain_bidi_lookup_payloads() {
    let text = "x".repeat(1_500_000);
    let mut analysis = Analysis::new();
    Analyzer::new().analyze(&text, &AnalysisOptions::default(), &mut analysis);

    assert_eq!(analysis.char_info().len(), text.len());
    assert!(analysis.bidi_levels().is_empty());
    // Long documents must leave space for shaping on a fragmented Wasm heap.
    // Bracket lookup data belongs to bidi resolution, not retained analysis.
    let retained_bytes = analysis.info.capacity() * size_of::<super::CharInfo>();
    assert!(
        retained_bytes <= 12_000_000,
        "retained {retained_bytes} bytes"
    );
    assert!(
        analysis
            .char_info()
            .iter()
            .all(|info| info.is_grapheme_start())
    );
}

#[test]
fn bracket_resolution_preserves_character_alignment_and_reuse() {
    let mut analyzer = Analyzer::new();
    let mut analysis = Analysis::new();
    for (text, expected) in [
        ("\u{05d0}(abc)\u{05d1}", &[1, 1, 2, 2, 2, 1, 1][..]),
        (
            "abc(\u{05d0}\u{05d1}\u{05d2})def",
            &[0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0][..],
        ),
    ] {
        analyzer.analyze(text, &AnalysisOptions::default(), &mut analysis);
        let levels: Vec<_> = analysis
            .bidi_levels()
            .iter()
            .map(|level| level.to_u8())
            .collect();
        assert_eq!(levels, expected);
        assert_eq!(analysis.char_info().len(), text.chars().count());
    }
    analyzer.analyze("plain", &AnalysisOptions::default(), &mut analysis);
    assert!(analysis.bidi_levels().is_empty());
    assert_eq!(analysis.char_info().len(), 5);
}

/// For some characters, determining word boundaries requires a dictionary lookup.
///
/// Without dictionaries, ICU4X reports such runs as being a single word. But note
/// UAX #29 Rule WB999 says that, without a dictionary, there should be word boundaries.
///
/// We do that patchup ourselves. Once this test starts failing, it's likely ICU4X now follows
/// that rule, and we can drop the patchup (the code calling [`super::has_word_dictionary`]).
/// Once that's the case, [`parley_data::Properties::needs_dictionary_word_break`] can also be
/// dropped.
#[test]
fn icu4x_word_segmentation_patchup_required() {
    let segmenter =
        WordSegmenter::new_for_non_complex_scripts(WordBreakInvariantOptions::default());
    let breaks: Vec<_> = segmenter.segment_str("中文文本测试").collect();
    assert_eq!(breaks, &[0, 18]);
}
