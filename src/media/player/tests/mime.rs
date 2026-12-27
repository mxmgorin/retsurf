use super::*;

#[test]
fn can_play_type_maps_decoder_coverage() {
    let cases = [
        ("audio/mpeg", SupportsMediaType::Probably),
        ("audio/wav", SupportsMediaType::Probably),
        ("audio/flac", SupportsMediaType::Probably),
        ("audio/aac", SupportsMediaType::Probably),
        ("audio/ogg", SupportsMediaType::Maybe),
        ("audio/ogg; codecs=vorbis", SupportsMediaType::Probably),
        ("audio/ogg; codecs=opus", SupportsMediaType::No),
        ("audio/mp4", SupportsMediaType::Maybe),
        (
            "audio/mp4; codecs=\"mp4a.40.2\"",
            SupportsMediaType::Probably,
        ),
        ("audio/mp4; codecs=alac", SupportsMediaType::No),
        ("AUDIO/MPEG", SupportsMediaType::Probably),
        ("video/mp4", SupportsMediaType::Maybe),
        (
            "video/mp4; codecs=\"avc1.42E01E, mp4a.40.2\"",
            SupportsMediaType::Probably,
        ),
        ("video/mp4; codecs=\"hvc1.1.6\"", SupportsMediaType::No),
        ("video/webm", SupportsMediaType::No),
        ("audio/webm", SupportsMediaType::No),
        ("", SupportsMediaType::No),
    ];
    for (mime, expected) in cases {
        assert_eq!(can_play_type(mime, true), expected, "for {mime:?}");
    }
    // The [video] switch takes video/* back to No; audio is unaffected.
    assert_eq!(can_play_type("video/mp4", false), SupportsMediaType::No);
    assert_eq!(
        can_play_type("audio/mpeg", false),
        SupportsMediaType::Probably
    );
}
