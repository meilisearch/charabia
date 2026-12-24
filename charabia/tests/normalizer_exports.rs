// Regression test for https://github.com/meilisearch/charabia/issues/370: the normalizers below
// must be reachable from the public `charabia::normalizer` module. Each test runs a single token
// through the exported normalizer; this is not meant to cover the full normalization behavior of
// the pipeline. Feature-gated normalizers are only tested when their feature is enabled.

use std::borrow::Cow;

#[cfg(feature = "greek")]
use charabia::normalizer::GreekNormalizer;
#[cfg(feature = "swedish-recomposition")]
use charabia::normalizer::SwedishRecompositionNormalizer;
use charabia::normalizer::{
    NonspacingMarkNormalizer, Normalizer, NormalizerOption, QuoteNormalizer,
};
#[cfg(feature = "swedish-recomposition")]
use charabia::Language;
use charabia::{Script, Token};

fn token<'o>(lemma: &'o str, script: Script) -> Token<'o> {
    Token { lemma: Cow::Borrowed(lemma), script, ..Default::default() }
}

#[test]
fn quote_normalizer_is_public() {
    let options = NormalizerOption::default();
    let token = QuoteNormalizer.normalize(token("l’l", Script::Latin), &options);
    assert_eq!(token.lemma(), "l'l");
}

#[test]
fn nonspacing_mark_normalizer_is_public() {
    let options = NormalizerOption::default();
    let token = NonspacingMarkNormalizer.normalize(token("ง่าย", Script::Thai), &options);
    assert_eq!(token.lemma(), "งาย");
}

#[cfg(feature = "greek")]
#[test]
fn greek_normalizer_is_public() {
    let options = NormalizerOption::default();
    let token = GreekNormalizer.normalize(token("Αγαπητός", Script::Greek), &options);
    assert_eq!(token.lemma(), "Αγαπητόσ");
}

#[cfg(feature = "swedish-recomposition")]
#[test]
fn swedish_recomposition_normalizer_is_public() {
    let options = NormalizerOption::default();
    let mut token = token("a\u{30a}", Script::Latin);
    token.language = Some(Language::Swe);
    let token = SwedishRecompositionNormalizer.normalize(token, &options);
    assert_eq!(token.lemma(), "å");
}
