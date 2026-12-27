use super::*;

const STARTS: Backend = Backend::Mock(Script::STARTS);
const FAILS_TO_START: Backend = Backend::Mock(Script {
    fails_to_start: true,
    ..Script::STARTS
});

/// Feeds `(pts, keyframe)` units through `chain`; returns the times of the pictures it output.
fn feed(chain: &mut DecoderChain, units: &[(f64, bool)]) -> Result<Vec<f64>, NoDecoder> {
    let mut shown = Vec::new();
    for &(pts, keyframe) in units {
        chain.decode(&[], pts, keyframe, |frame| shown.push(frame.pts()))?;
    }
    Ok(shown)
}

#[test]
fn opens_the_first_backend_that_starts() {
    let mut chain = DecoderChain::new(vec![FAILS_TO_START, STARTS], Vec::new());
    let shown = feed(&mut chain, &[(0.0, true), (0.5, false)]).unwrap();
    assert_eq!(shown, [0.0, 0.5]);
    assert_eq!(chain.current, 1);
}

#[test]
fn skips_units_until_a_keyframe() {
    let mut chain = DecoderChain::new(vec![STARTS], Vec::new());
    let shown = feed(
        &mut chain,
        &[(0.0, false), (0.5, false), (1.0, true), (1.5, false)],
    )
    .unwrap();
    assert_eq!(shown, [1.0, 1.5]);
}

#[test]
fn reopens_the_same_backend_after_a_rejected_unit() {
    let rejects_second = Backend::Mock(Script {
        rejects_unit: Some(1),
        ..Script::STARTS
    });
    let mut chain = DecoderChain::new(vec![rejects_second, STARTS], Vec::new());
    let shown = feed(
        &mut chain,
        &[(0.0, true), (0.5, false), (1.0, false), (1.5, true)],
    )
    .unwrap();
    assert_eq!(shown, [0.0, 1.5]);
    assert_eq!(chain.current, 0);
}

#[test]
fn gives_up_once_every_backend_fails_to_start() {
    let mut chain = DecoderChain::new(vec![FAILS_TO_START, FAILS_TO_START], Vec::new());
    assert!(feed(&mut chain, &[(0.0, true)]).is_err());
    assert!(feed(&mut chain, &[(0.5, true)]).is_err());
    assert_eq!(chain.current, 2);
}

#[test]
fn finish_passes_held_pictures_in_order() {
    let reorders = Backend::Mock(Script {
        reorder: 2,
        ..Script::STARTS
    });
    let mut chain = DecoderChain::new(vec![reorders], Vec::new());
    let mut shown = feed(&mut chain, &[(0.0, true), (0.5, false), (1.0, false)]).unwrap();
    assert_eq!(shown, [0.0]);
    chain.finish(|frame| shown.push(frame.pts()));
    assert_eq!(shown, [0.0, 0.5, 1.0]);
    assert!(!chain.close());
}
