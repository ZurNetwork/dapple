use dapple::{DepthWarning, Limits};

#[test]
fn defaults_are_the_designs() {
    let l = Limits::default();
    assert_eq!(l.tag_chars(), 255);
    assert_eq!(l.search_terms(), 40);
    assert_eq!(l.search_depth(), 16);
    assert_eq!(l.search_chars(), 4_096);
    assert_eq!(l.change_chars(), 16_384);
}

#[test]
fn depth_16_gives_no_warning() {
    let (l, w) = Limits::default().with_search_depth(16);
    assert_eq!(l.search_depth(), 16);
    assert_eq!(w, None);
    let (_, w) = Limits::default().with_search_depth(0);
    assert_eq!(w, None);
}

#[test]
fn depth_17_gives_limits_and_warning() {
    let (l, w) = Limits::default().with_search_depth(17);
    assert_eq!(l.search_depth(), 17);
    assert_eq!(w, Some(DepthWarning { depth: 17 }));
    assert!(
        w.unwrap()
            .to_string()
            .contains("Depth over 16 is not recommended")
    );
}

#[test]
fn new_warns_on_the_same_boundary() {
    let (l, w) = Limits::new(1, 2, 16, 4, 5);
    assert_eq!(
        (l.tag_chars(), l.search_terms(), l.search_depth()),
        (1, 2, 16)
    );
    assert_eq!((l.search_chars(), l.change_chars()), (4, 5));
    assert_eq!(w, None);
    let (l, w) = Limits::new(1, 2, 17, 4, 5);
    assert_eq!(l.search_depth(), 17);
    assert_eq!(w, Some(DepthWarning { depth: 17 }));
}

#[test]
fn every_limit_takes_extremes() {
    let l = Limits::default()
        .with_tag_chars(usize::MAX)
        .with_search_terms(usize::MAX)
        .with_search_chars(usize::MAX)
        .with_change_chars(usize::MAX);
    let (l, w) = l.with_search_depth(usize::MAX);
    assert_eq!(l.tag_chars(), usize::MAX);
    assert_eq!(l.search_terms(), usize::MAX);
    assert_eq!(l.search_depth(), usize::MAX);
    assert_eq!(l.search_chars(), usize::MAX);
    assert_eq!(l.change_chars(), usize::MAX);
    assert_eq!(w, Some(DepthWarning { depth: usize::MAX }));

    let l = Limits::default()
        .with_tag_chars(0)
        .with_search_terms(0)
        .with_search_chars(0)
        .with_change_chars(0);
    assert_eq!(
        (
            l.tag_chars(),
            l.search_terms(),
            l.search_chars(),
            l.change_chars()
        ),
        (0, 0, 0, 0)
    );
    let (l, _) = Limits::new(usize::MAX, usize::MAX, usize::MAX, usize::MAX, usize::MAX);
    assert_eq!(l.search_depth(), usize::MAX);
}

#[test]
fn limits_are_copy() {
    let a = Limits::default();
    let b = a;
    assert_eq!(a, b);
}
