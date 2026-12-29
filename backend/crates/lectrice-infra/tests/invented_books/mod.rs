//! Three invented texts, long enough to measure how fast the voice reads: a story, a manual and an essay with long sentences.

use lectrice_domain::BlockKind::{self, Heading, ListItem, Paragraph};
use lectrice_domain::{Block, Document, DocumentId, Sentence, SentenceId};

type Blocks = &'static [(BlockKind, &'static [&'static str])];

pub const STORY: Blocks = &[
    (Heading, &["The Lamp at the End of the Pier"]),
    (
        Paragraph,
        &[
            "Every evening, just before the last ferry came in, old Marta walked to the end of the pier and lit the lamp.",
            "Nobody had asked her to do it.",
            "The harbour had electric lights now, bright ones on tall poles, and the ferry captain could have found his way with his eyes closed.",
            "Still, she went.",
        ],
    ),
    (
        Paragraph,
        &[
            "On the first day of winter the wind blew so hard that the gulls stayed on the ground.",
            "Marta tied her scarf twice, took the matches from the tin box, and closed the door behind her.",
            "Halfway along the pier she met a boy she did not know.",
            "He was sitting on a coil of rope, and he was counting the waves.",
        ],
    ),
    (
        Paragraph,
        &[
            "\u{201c}How many so far?\u{201d} she asked.",
            "\u{201c}Four hundred and twelve,\u{201d} said the boy, without looking up.",
            "\u{201c}That is a good number to stop at.\u{201d}",
            "He thought about it, nodded, and walked with her to the lamp.",
        ],
    ),
    (Heading, &["A Letter from the Island"]),
    (
        Paragraph,
        &[
            "In the morning there was a letter under the door.",
            "It was damp at the corners, and the ink had run a little, but the words were clear enough.",
            "Someone on the island had seen the light, and wanted to say thank you.",
            "Marta read it three times, folded it, and put it in the tin box with the matches.",
            "Then she made two cups of tea, because the boy was already waiting on the step.",
        ],
    ),
    (
        Paragraph,
        &[
            "They did not talk much that winter.",
            "He carried the oil, she trimmed the wick, and the lamp burned a little longer each night.",
            "When spring came, and the evenings grew light, neither of them said that it was no longer needed.",
        ],
    ),
];

pub const MANUAL: Blocks = &[
    (Heading, &["Setting Up the Weather Station"]),
    (
        Paragraph,
        &[
            "This chapter explains how to unpack, mount and test the station.",
            "Set aside about an hour, and read all the steps once before you begin.",
            "You need a ladder, a spirit level, and a screwdriver with a narrow tip.",
        ],
    ),
    (Heading, &["Choosing a Place"]),
    (
        Paragraph,
        &[
            "The sensor should stand in the open, at least two metres above the ground.",
            "Keep it away from walls, chimneys and air vents, because warm air changes the readings.",
            "A garden post is better than a balcony, and a balcony is better than a window sill.",
        ],
    ),
    (Paragraph, &["Before you drill any holes, check the following points:"]),
    (ListItem, &["The post is upright and does not move in the wind."]),
    (ListItem, &["The solar panel faces south, and no tree throws a shadow on it at noon."]),
    (ListItem, &["The base unit is less than fifty metres away.", "Thick walls shorten that distance."]),
    (ListItem, &["You can reach the rain gauge to clean it."]),
    (Heading, &["The First Reading"]),
    (
        Paragraph,
        &[
            "Press the round button on the base unit until the small light blinks twice.",
            "The unit now looks for the sensor, which can take up to three minutes.",
            "When the connection works, the temperature appears on the left and the humidity on the right.",
            "If you see two short lines instead, move the base unit closer and try again.",
        ],
    ),
    (
        Paragraph,
        &[
            "Leave the station alone for a full day before you trust its numbers.",
            "The sensor has to get used to the air around it, and the first readings are often a little too high.",
            "After that, compare it with a thermometer you know, and enter the difference in the settings.",
        ],
    ),
];

pub const ESSAY: Blocks = &[
    (Heading, &["On Walking Slowly"]),
    (
        Paragraph,
        &[
            "There is a kind of walking that has no purpose, or whose purpose is so well hidden that the walker, if asked, would have to invent one.",
            "It is slower than the walk to the station, more upright than the walk home, and it stops, without warning, in front of doors, dogs, puddles and shop windows that sell nothing the walker needs.",
        ],
    ),
    (
        Paragraph,
        &[
            "Most cities are not built for it; they are built for arriving.",
            "Their streets are straight where a curve would be kinder, their benches face the traffic, and their signs, which are very good at saying how far away a thing is, never say whether the way there is worth the time.",
            "And yet the slow walker finds a path, because every city, however busy, has a back side: a lane behind the bakery, a canal nobody has renamed, a row of garages with one blue door.",
        ],
    ),
    (Heading, &["What One Sees"]),
    (
        Paragraph,
        &[
            "Someone who walks slowly notices that the same tree is a different tree in the morning, that the postman hums, that the third step of the library is worn down on the left, and that the clock on the town hall, which everybody trusts, is four minutes late.",
            "None of this is useful.",
            "But it adds up, day after day, to the feeling that a place is not only somewhere one sleeps and works, but something one could describe, with some patience, to a stranger.",
        ],
    ),
    (
        Paragraph,
        &[
            "Perhaps that is reason enough.",
            "We measure our days in what we finished, and so we should, now and then, take a walk that cannot be finished, only ended.",
        ],
    ),
];

pub const ALL: [(&str, Blocks); 3] = [("story", STORY), ("manual", MANUAL), ("essay", ESSAY)];

/// `number` makes the document's id.
pub fn document(number: u32, blocks: Blocks) -> Document {
    let mut ids = (0..).map(SentenceId);
    let blocks = (0..).zip(blocks).map(|(id, (kind, sentences))| Block {
        id,
        kind: *kind,
        level: (*kind == Heading).then_some(1),
        page_index: 1,
        spoken: true,
        text: None,
        sentences: sentences.iter().zip(&mut ids).map(|(text, id)| Sentence { id, text: text.to_string(), page_index: 1, speech_text: None }).collect(),
        cue: None,
        image: None,
    });
    Document {
        blocks: blocks.collect(),
        id: DocumentId::parse(&format!("{number:064x}")).unwrap(),
        title: "An Invented Book".into(),
        source_file_name: "invented.pdf".into(),
        page_count: 1,
        cleaner_version: 1,
        pages: Vec::new(),
        toc: Vec::new(),
    }
}
