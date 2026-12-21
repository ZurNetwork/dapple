//! "Hydration": six rows. Rows 4 to 6 are writes with no rulesets.

use dapple::hydrate;

use crate::kennel::{options, set, tags, taxonomy, texts, words, write};

#[test]
fn row_1_derive_on_adds_what_the_tags_imply_and_replaces_the_alias() {
    let got = hydrate(tags("lion wolf fox shiba"), &taxonomy(), &options(true));
    assert_eq!(
        texts(&got),
        words("lion feline mammal wolf canine fox vulpine shiba_inu")
    );
}

#[test]
fn row_2_hydrating_the_result_again_gives_the_same() {
    let once = hydrate(tags("lion wolf fox shiba"), &taxonomy(), &options(true));
    let twice = hydrate(&once, &taxonomy(), &options(true));
    assert_eq!(once, twice);
    assert_eq!(
        texts(&twice),
        words("lion feline mammal wolf canine fox vulpine shiba_inu")
    );
}

#[test]
fn row_3_derive_off_still_replaces_the_alias() {
    let got = hydrate(tags("lion wolf fox shiba"), &taxonomy(), &options(false));
    assert_eq!(texts(&got), words("lion wolf fox shiba_inu"));
}

#[test]
fn row_4_removing_mammal_with_derive_on_brings_it_back() {
    let start = set("lion feline mammal", &[]);
    let got = write(&start, "-mammal", &taxonomy(), true).unwrap();
    assert_eq!(texts(&got), words("lion feline mammal"));
}

#[test]
fn row_5_removing_mammal_with_derive_off_leaves_it_removed() {
    let start = set("lion feline mammal", &[]);
    let got = write(&start, "-mammal", &taxonomy(), false).unwrap();
    assert_eq!(texts(&got), words("lion feline"));
}

#[test]
fn row_6_removing_an_alias_removes_its_target() {
    let start = set("shiba harness", &[]);
    let got = write(&start, "-shiba", &taxonomy(), false).unwrap();
    assert_eq!(texts(&got), words("harness"));
}
