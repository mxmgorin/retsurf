//! AVCC to Annex-B: MP4 sample framing, parameter sets and NAL unit flags.

/// AVCC framing: length-prefix size and Annex-B SPS/PPS from avcC.
pub(super) struct AvccFormat {
    len_size: usize,
    pub(super) headers: Vec<u8>,
}

const START_CODE: [u8; 4] = [0, 0, 0, 1];

const NAL_TYPE_MASK: u8 = 0x1F;
const NAL_REF_IDC_MASK: u8 = 0x60;
const NAL_TYPE_IDR: u8 = 5;
const NAL_TYPE_SPS: u8 = 7;

/// SPS byte holding level_idc: after the NAL header, profile_idc and constraint flags.
const SPS_LEVEL_OFFSET: usize = 3;

/// Highest level_idc openh264 accepts (level 5.2); it rejects any SPS above it.
const MAX_LEVEL_IDC: u8 = 52;

/// Caps an SPS unit's level_idc at [`MAX_LEVEL_IDC`]; other NAL units are left as they are.
fn clamp_sps_level(unit: &mut [u8]) {
    let is_sps = unit
        .first()
        .is_some_and(|nal| nal & NAL_TYPE_MASK == NAL_TYPE_SPS);
    if let Some(level) = unit.get_mut(SPS_LEVEL_OFFSET).filter(|_| is_sps) {
        *level = (*level).min(MAX_LEVEL_IDC);
    }
}

impl AvccFormat {
    /// ISO 14496-15 AVCDecoderConfigurationRecord.
    pub(super) fn parse(data: &[u8]) -> Option<Self> {
        if data.len() < 7 || data[0] != 1 {
            return None;
        }
        let len_size = (data[4] & 0x03) as usize + 1;
        let mut headers = Vec::new();
        let mut pos = 6;
        let mut copy_units = |count: usize, pos: &mut usize| -> Option<()> {
            for _ in 0..count {
                let len = u16::from_be_bytes([*data.get(*pos)?, *data.get(*pos + 1)?]) as usize;
                *pos += 2;
                let unit = data.get(*pos..*pos + len)?;
                headers.extend_from_slice(&START_CODE);
                let start = headers.len();
                headers.extend_from_slice(unit);
                clamp_sps_level(&mut headers[start..]);
                *pos += len;
            }
            Some(())
        };
        copy_units((data[5] & 0x1F) as usize, &mut pos)?;
        let pps_count = *data.get(pos)? as usize;
        pos += 1;
        copy_units(pps_count, &mut pos)?;
        (!headers.is_empty()).then_some(Self { len_size, headers })
    }

    /// Length-prefixed NALs -> start codes; reports whether an IDR is present.
    pub(super) fn to_annexb(&self, sample: &[u8]) -> (Vec<u8>, bool) {
        let mut out = Vec::with_capacity(sample.len() + 8);
        let mut keyframe = false;
        for unit in self.units(sample) {
            keyframe |= is_idr(unit);
            out.extend_from_slice(&START_CODE);
            let start = out.len();
            out.extend_from_slice(unit);
            clamp_sps_level(&mut out[start..]);
        }
        (out, keyframe)
    }

    /// Whether a length-prefixed sample carries an IDR unit.
    pub(super) fn has_idr(&self, sample: &[u8]) -> bool {
        self.units(sample).any(is_idr)
    }

    /// Whether a length-prefixed sample carries a unit with a nonzero nal_ref_idc; skipping a
    /// sample without one breaks no later picture.
    pub(super) fn has_reference(&self, sample: &[u8]) -> bool {
        self.units(sample).any(is_reference)
    }

    /// The NAL units of a length-prefixed sample, up to the first empty or truncated one.
    fn units<'a>(&self, sample: &'a [u8]) -> impl Iterator<Item = &'a [u8]> {
        let len_size = self.len_size;
        let mut pos = 0;
        std::iter::from_fn(move || {
            let prefix = sample.get(pos..pos + len_size)?;
            let len = prefix
                .iter()
                .fold(0usize, |len, &byte| len << 8 | usize::from(byte));
            let start = pos + len_size;
            let unit = sample
                .get(start..start.checked_add(len)?)
                .filter(|unit| !unit.is_empty())?;
            pos = start + len;
            Some(unit)
        })
    }
}

fn is_idr(unit: &[u8]) -> bool {
    unit.first()
        .is_some_and(|nal| nal & NAL_TYPE_MASK == NAL_TYPE_IDR)
}

fn is_reference(unit: &[u8]) -> bool {
    unit.first().is_some_and(|nal| nal & NAL_REF_IDC_MASK != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// avcC with one SPS `[0x67, 1, 2]` and one PPS `[0x68, 3]`, 4-byte lengths.
    fn avcc() -> Vec<u8> {
        let mut out = vec![1, 0x42, 0, 30, 0xFF, 0xE1];
        out.extend_from_slice(&3u16.to_be_bytes());
        out.extend_from_slice(&[0x67, 1, 2]);
        out.push(1);
        out.extend_from_slice(&2u16.to_be_bytes());
        out.extend_from_slice(&[0x68, 3]);
        out
    }

    #[test]
    fn parses_avcc_headers() {
        let format = AvccFormat::parse(&avcc()).unwrap();
        assert_eq!(format.len_size, 4);
        assert_eq!(
            format.headers,
            [&START_CODE[..], &[0x67, 1, 2], &START_CODE[..], &[0x68, 3]].concat()
        );
        assert!(AvccFormat::parse(&[]).is_none());
        assert!(AvccFormat::parse(&[2, 0, 0, 0, 0xFF, 0xE0, 0]).is_none());
    }

    #[test]
    fn rewrites_lengths_and_flags_idr() {
        let format = AvccFormat::parse(&avcc()).unwrap();
        // One non-IDR NAL (type 1), then an IDR (type 5).
        let mut sample = Vec::new();
        sample.extend_from_slice(&2u32.to_be_bytes());
        sample.extend_from_slice(&[0x41, 0xAA]);
        sample.extend_from_slice(&3u32.to_be_bytes());
        sample.extend_from_slice(&[0x65, 0xBB, 0xCC]);

        let (annexb, keyframe) = format.to_annexb(&sample);
        assert!(keyframe);
        assert!(format.has_idr(&sample));
        assert_eq!(
            annexb,
            [
                &START_CODE[..],
                &[0x41, 0xAA],
                &START_CODE[..],
                &[0x65, 0xBB, 0xCC]
            ]
            .concat()
        );

        let (only_p, keyframe) = format.to_annexb(&sample[..6]);
        assert!(!keyframe);
        assert!(!format.has_idr(&sample[..6]));
        assert_eq!(only_p, [&START_CODE[..], &[0x41, 0xAA]].concat());
    }

    #[test]
    fn clamps_sps_level_to_decoder_max() {
        let sps = |level: u8| vec![0x67, 100, 0, level, 0xAC];
        let mut record = vec![1, 100, 0, 62, 0xFF, 0xE1];
        record.extend_from_slice(&5u16.to_be_bytes());
        record.extend_from_slice(&sps(62));
        record.push(1);
        record.extend_from_slice(&2u16.to_be_bytes());
        record.extend_from_slice(&[0x68, 62]);
        let format = AvccFormat::parse(&record).unwrap();
        assert_eq!(
            format.headers,
            [
                &START_CODE[..],
                &sps(MAX_LEVEL_IDC),
                &START_CODE[..],
                &[0x68, 62]
            ]
            .concat()
        );

        let mut sample = 5u32.to_be_bytes().to_vec();
        sample.extend_from_slice(&sps(62));
        assert_eq!(
            format.to_annexb(&sample).0,
            [&START_CODE[..], &sps(MAX_LEVEL_IDC)].concat()
        );

        let mut supported = 5u32.to_be_bytes().to_vec();
        supported.extend_from_slice(&sps(31));
        assert_eq!(
            format.to_annexb(&supported).0,
            [&START_CODE[..], &sps(31)].concat()
        );
    }

    #[test]
    fn flags_reference_units() {
        let format = AvccFormat::parse(&avcc()).unwrap();
        let sample = |units: &[&[u8]]| {
            let mut out = Vec::new();
            for unit in units {
                out.extend_from_slice(&(unit.len() as u32).to_be_bytes());
                out.extend_from_slice(unit);
            }
            out
        };
        // SEI and a non-reference slice: nal_ref_idc 0 in both.
        assert!(!format.has_reference(&sample(&[&[0x06, 0xAA], &[0x01, 0xBB]])));
        assert!(format.has_reference(&sample(&[&[0x06, 0xAA], &[0x41, 0xBB]])));
        assert!(format.has_reference(&sample(&[&[0x65, 0xBB]])));
        // In-band parameter sets ahead of a non-reference slice.
        assert!(format.has_reference(&sample(&[&[0x67, 1, 2], &[0x01, 0xBB]])));
    }

    /// Truncated or lying length prefixes must not panic or read past the end.
    #[test]
    fn tolerates_malformed_samples() {
        let format = AvccFormat::parse(&avcc()).unwrap();
        let mut lying = Vec::new();
        lying.extend_from_slice(&100u32.to_be_bytes());
        lying.push(0x65);
        let (out, keyframe) = format.to_annexb(&lying);
        assert!(out.is_empty());
        assert!(!keyframe);
        assert!(!format.has_idr(&lying));
        assert_eq!(format.to_annexb(&[0, 0]).0, Vec::<u8>::new());
    }
}
