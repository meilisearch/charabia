use std::sync::LazyLock;

use fst::raw::Fst;

use crate::segmenter::utils::{BufferingStrategy, FstSegmenter};
use crate::segmenter::Segmenter;

/// German specialized [`Segmenter`].
///
/// This Segmenter uses a dictionary encoded as an FST to segment the provided text.
pub struct GermanSegmenter;

/// Minimum number of characters a decomposed compound part needs to be
/// emitted as its own segment.
///
/// The dictionary contains short compound parts, so decomposing a word can
/// leave incoherent fragments such as `e` in `sporthalle` or `en` in
/// `wallboxen`. Shorter fragments are merged into the longer adjacent part
/// instead of being indexed as standalone tokens.
///
/// Three characters keeps valid short parts such as `Eis` in `Eisbrecher`
/// while dropping the one- and two-character leftovers.
const MIN_COMPOUND_PART_CHARS: usize = 3;

static WORDS_FST: LazyLock<Fst<&[u8]>> = LazyLock::new(|| {
    Fst::new(&include_bytes!("../../dictionaries/fst/german/words.fst")[..]).unwrap()
});

static FST_SEGMENTER: LazyLock<FstSegmenter> = LazyLock::new(|| {
    // no max char count, so the segmenter will buffer the sequence until the next match is found
    FstSegmenter::new(&WORDS_FST, BufferingStrategy::UntilNextMatch { max_char_count: None })
});

impl Segmenter for GermanSegmenter {
    fn segment_str<'o>(&self, to_segment: &'o str) -> Box<dyn Iterator<Item = &'o str> + 'o> {
        let parts = FST_SEGMENTER.segment_str(to_segment).collect();
        Box::new(merge_short_parts(to_segment, parts))
    }
}

/// Merges parts shorter than [`MIN_COMPOUND_PART_CHARS`] into the longer
/// adjacent part, so no incoherent short fragment is emitted on its own.
fn merge_short_parts<'o>(
    original: &'o str,
    parts: Vec<&'o str>,
) -> impl Iterator<Item = &'o str> + 'o {
    let mut offset = 0;
    let mut ranges: Vec<(usize, usize)> = parts
        .into_iter()
        .map(|part| {
            let start = offset;
            offset += part.len();
            (start, offset)
        })
        .collect();
    debug_assert_eq!(offset, original.len(), "the FST segmenter must cover the whole input");

    let mut i = 0;
    while i < ranges.len() {
        let (start, end) = ranges[i];
        if ranges.len() == 1 || part_char_count(original, ranges[i]) >= MIN_COMPOUND_PART_CHARS {
            i += 1;
            continue;
        }

        let previous = i.checked_sub(1).map(|previous| ranges[previous]);
        let next = ranges.get(i + 1).copied();
        let merge_into_previous = match (previous, next) {
            (Some(previous), Some(next)) => {
                part_char_count(original, previous) >= part_char_count(original, next)
            }
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => unreachable!("a short part always has a neighbour"),
        };

        if merge_into_previous {
            ranges[i - 1].1 = end;
        } else {
            ranges[i + 1].0 = start;
        }
        ranges.remove(i);
    }

    ranges.into_iter().map(move |(start, end)| &original[start..end])
}

fn part_char_count(original: &str, (start, end): (usize, usize)) -> usize {
    original[start..end].chars().count()
}

// Test the segmenter:
#[cfg(test)]
mod test {
    use crate::segmenter::test::test_segmenter;

    const TEXT: &str =
        "Der Dampfschifffahrtskapitän fährt über den Mittellandkanal zur Strombrücke Magdeburg 123 456. Feuchteschutz insgesamt";

    const SEGMENTED: &[&str] = &[
        "Der",
        " ",
        "Dampf",
        "schifffahrts",
        "kapitän",
        " ",
        "fährt",
        " ",
        "über",
        " ",
        "den",
        " ",
        "Mittel",
        "land",
        "kanal",
        " ",
        "zur",
        " ",
        "Strom",
        "brücke",
        " ",
        "Magdeburg",
        " ",
        "123",
        " ",
        "456",
        ". ",
        "Feuchte",
        "schutz",
        " ",
        "ins",
        "gesamt",
    ];

    const TOKENIZED: &[&str] = &[
        "der",
        " ",
        "dampf",
        "schifffahrts",
        "kapitan",
        " ",
        "fahrt",
        " ",
        "uber",
        " ",
        "den",
        " ",
        "mittel",
        "land",
        "kanal",
        " ",
        "zur",
        " ",
        "strom",
        "brucke",
        " ",
        "magdeburg",
        " ",
        "123",
        " ",
        "456",
        ". ",
        "feuchte",
        "schutz",
        " ",
        "ins",
        "gesamt",
    ];

    // Macro that runs several tests on the Segmenter.
    test_segmenter!(GermanSegmenter, TEXT, SEGMENTED, TOKENIZED, Script::Latin, Language::Deu);

    macro_rules! test_segmentation {
        ($text:expr, $segmented:expr, $name:ident) => {
            #[test]
            fn $name() {
                let segmented_text: Vec<_> = GermanSegmenter.segment_str($text).collect::<Vec<_>>();
                assert_eq!(segmented_text, $segmented);
            }
        };
    }

    test_segmentation!(
        "Literaturverwaltungsprogramm",
        &["Literatur", "verwaltungs", "programm"],
        word1
    );
    test_segmentation!("Schreibprozess", &["Schreib", "prozess"], word2);
    test_segmentation!("Interkulturalität", &["Inter", "kulturalität"], word3);
    test_segmentation!("Wissensorganisation", &["Wissens", "organisation"], word4);
    test_segmentation!("Aufgabenplanung", &["Aufgaben", "planung"], word5);
    test_segmentation!("Eisbrecher", &["Eis", "brecher"], word6);
    test_segmentation!("Zuckerei", &["Zuckerei"], word7);
    test_segmentation!("Glatteis", &["Glatt", "eis"], word8);
    test_segmentation!("Sinnfindung", &["Sinn", "findung"], word9);
    test_segmentation!(
        "Donaudampfschifffahrtsgesellschaftskapitän",
        &["Donau", "dampf", "schifffahrts", "gesellschafts", "kapitän"],
        word10
    );
    test_segmentation!(
        "Rindfleischetikettierungsüberwachungsaufgabenübertragungsgesetz",
        &[
            "Rind",
            "fleisch",
            "etikettierungs",
            "überwachungs",
            "aufgaben",
            "übertragungs",
            "gesetz"
        ],
        word11
    );
    test_segmentation!(
        "Nahrungsmittelunverträglichkeitsdiagnoseverfahren",
        &["Nahrungs", "mittel", "unverträglichkeits", "diagnose", "verfahren"],
        word12
    );
    test_segmentation!("Volleyball", &["Volley", "ball"], word13);
    test_segmentation!("Fußball", &["Fuß", "ball"], word14);
    test_segmentation!("Beachvolleyball", &["Beach", "volley", "ball"], word15);
    test_segmentation!("Basketball", &["Basket", "ball"], word16);
    test_segmentation!("Handball", &["Hand", "ball"], word17);
    test_segmentation!("Spikeball", &["Spike", "ball"], word18);
    test_segmentation!("sporthalle", &["sport", "halle"], word19);
    test_segmentation!("wallboxen", &["wall", "boxen"], word20);
}
