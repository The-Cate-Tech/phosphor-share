// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Six words that stand for a device's key, for two people to read to each other.
//!
//! Six of 256 words are 48 bits. Someone who wants a key with the same words has to make
//! keys until one fits, and every try costs 200,000 rounds here, which adds about 17 bits
//! (D20). The order of the list is part of the result, so it never changes.

use crate::Fp;
use std::num::NonZeroU32;

const ROUNDS: NonZeroU32 = NonZeroU32::new(200_000).unwrap();

pub fn words(fp: &Fp) -> String {
    let mut o = [0u8; 6];
    ring::pbkdf2::derive(ring::pbkdf2::PBKDF2_HMAC_SHA256, ROUNDS, b"phosphor device words 1", &fp.0, &mut o);
    o.map(|b| LIST[b as usize]).join("-")
}

#[rustfmt::skip]
const LIST: [&str; 256] = [
    "acorn", "actor", "album", "almond", "amber", "anchor", "angel", "apple", "apron", "arrow", "atlas", "autumn",
    "bacon", "badge", "bagel", "baker", "bamboo", "banana", "banjo", "barrel", "basket", "beacon", "beaver", "bishop",
    "blanket", "blossom", "bonfire", "bottle", "bridge", "bronze", "bucket", "butter", "button", "cabin", "cactus", "camel",
    "camera", "candle", "canoe", "canyon", "carpet", "carrot", "castle", "cedar", "cello", "chapel", "cheese", "cherry",
    "chimney", "cinema", "circle", "citrus", "clover", "cobalt", "coffee", "comet", "copper", "coral", "cotton", "cousin",
    "cradle", "crayon", "cricket", "crystal", "daisy", "dancer", "denim", "dentist", "desert", "diamond", "dinner", "dolphin",
    "donkey", "dragon", "drummer", "eagle", "echo", "elbow", "ember", "emerald", "engine", "falcon", "farmer", "feather",
    "fiddle", "finger", "flame", "flute", "forest", "fossil", "fountain", "galaxy", "garden", "garlic", "gentle", "ginger",
    "giraffe", "glacier", "glove", "goblet", "golden", "granite", "guitar", "hammer", "harbor", "harvest", "hazel", "helmet",
    "hermit", "hexagon", "hickory", "honey", "horizon", "hotel", "iceberg", "igloo", "indigo", "insect", "island", "ivory",
    "jacket", "jaguar", "jasmine", "jelly", "jewel", "jigsaw", "journal", "jungle", "kettle", "keyhole", "kitchen", "kitten",
    "koala", "ladder", "lagoon", "lantern", "laundry", "lemon", "leopard", "library", "lilac", "lizard", "lobster", "lotus",
    "lumber", "magnet", "mango", "maple", "marble", "market", "meadow", "melon", "mirror", "mitten", "monkey", "mosaic",
    "mountain", "muffin", "museum", "mustard", "napkin", "nectar", "needle", "nickel", "noodle", "north", "nutmeg", "oasis",
    "ocean", "olive", "onion", "opera", "orange", "orchard", "otter", "oyster", "paddle", "palace", "panda", "parrot",
    "pasta", "peanut", "pebble", "pencil", "penguin", "pepper", "piano", "pickle", "pigeon", "pillow", "pirate", "planet",
    "plaza", "pocket", "pony", "popcorn", "prairie", "pretzel", "pumpkin", "puzzle", "quarry", "quilt", "rabbit", "radish",
    "raven", "ribbon", "river", "robin", "rocket", "saddle", "saffron", "salmon", "sandal", "scarf", "season", "shadow",
    "shovel", "silver", "sketch", "slipper", "snow", "sparrow", "spider", "spiral", "sunset", "tablet", "teapot", "temple",
    "thimble", "thunder", "ticket", "tiger", "timber", "tomato", "trumpet", "tulip", "tunnel", "turtle", "umbrella", "valley",
    "vanilla", "velvet", "village", "violin", "waffle", "wagon", "walnut", "walrus", "willow", "window", "winter", "wizard",
    "yellow", "yogurt", "zebra", "zipper",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_no_doubles() {
        assert_eq!(LIST.iter().collect::<std::collections::HashSet<_>>().len(), 256);
    }

    #[test]
    fn the_same_forever() {
        // If this fails, everyone's words have changed and nobody can compare any more.
        assert_eq!(words(&Fp([0; 32])), "tomato-quilt-beaver-onion-button-leopard");
        assert_ne!(words(&Fp([0; 32])), words(&Fp([1; 32])));
    }
}
