#[kani::proof]
#[kani::unwind(17)]
fn adjacency_up_to_16_bytes_matches_logical_line_endings() {
    let bytes: [u8; 16] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let gap = &bytes[..length];
    let mut endings = 0;
    for (index, byte) in gap.iter().enumerate() {
        if *byte == b'\r' || *byte == b'\n' && (index == 0 || gap[index - 1] != b'\r') {
            endings += 1;
        }
    }
    let expected = gap.iter().all(u8::is_ascii_whitespace) && endings == 1;
    let actual = production::adjacent(gap);
    assert_eq!(
        actual, expected,
        "adjacency agrees with the bounded byte specification"
    );
    kani::cover!(actual);
    kani::cover!(!actual);
}

fn check_run<const N: usize>() {
    let members: [production::Member; N] = std::array::from_fn(|_| production::Member {
        joins_previous: kani::any(),
        pattern: kani::any(),
    });
    let actual = production::kept_patterns(&members);
    assert_eq!(actual.len(), N, "every member receives one decision");
    if N == 0 {
        kani::cover!(actual.is_empty());
    } else {
        let index: usize = kani::any();
        kani::assume(index < N);
        let mut first = index;
        while first > 0 && members[first].joins_previous {
            first -= 1;
        }
        let mut last = index + 1;
        while last < N && members[last].joins_previous {
            last += 1;
        }
        let mut expected = None;
        for member in &members[first..last] {
            if let Some(pattern) = member.pattern {
                expected = Some(expected.map_or(pattern, |previous: usize| previous.min(pattern)));
            }
        }
        assert_eq!(
            actual[index], expected,
            "only matches inside this run keep its member"
        );
        kani::cover!(actual[index].is_some());
        kani::cover!(actual[index].is_none());
    }
}

#[kani::proof]
#[kani::unwind(9)]
fn blocks_of_8_members_keep_exactly_the_matching_run() {
    check_run::<8>();
}

#[kani::proof]
#[kani::unwind(8)]
fn blocks_of_7_members_keep_exactly_the_matching_run() {
    check_run::<7>();
}

#[kani::proof]
#[kani::unwind(7)]
fn blocks_of_6_members_keep_exactly_the_matching_run() {
    check_run::<6>();
}

#[kani::proof]
#[kani::unwind(6)]
fn blocks_of_5_members_keep_exactly_the_matching_run() {
    check_run::<5>();
}

#[kani::proof]
#[kani::unwind(5)]
fn blocks_of_4_members_keep_exactly_the_matching_run() {
    check_run::<4>();
}

#[kani::proof]
#[kani::unwind(4)]
fn blocks_of_3_members_keep_exactly_the_matching_run() {
    check_run::<3>();
}

#[kani::proof]
#[kani::unwind(3)]
fn blocks_of_2_members_keep_exactly_the_matching_run() {
    check_run::<2>();
}

#[kani::proof]
#[kani::unwind(2)]
fn blocks_of_1_members_keep_exactly_the_matching_run() {
    check_run::<1>();
}

#[kani::proof]
#[kani::unwind(1)]
fn blocks_of_0_members_keep_exactly_the_matching_run() {
    check_run::<0>();
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(17)]
fn reject_joining_across_a_blank_line() {
    assert!(
        production::adjacent(b"\n\n"),
        "probe: joining across a blank line"
    );
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(17)]
fn reject_joining_across_code() {
    assert!(
        production::adjacent(b"\ncode"),
        "probe: joining across code"
    );
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(17)]
fn reject_counting_crlf_as_two_endings() {
    assert!(!production::adjacent(b"\r\n"), "probe: counting CRLF twice");
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(17)]
fn reject_keeping_only_the_matching_member() {
    let members = [
        production::Member {
            joins_previous: false,
            pattern: None,
        },
        production::Member {
            joins_previous: true,
            pattern: Some(0),
        },
        production::Member {
            joins_previous: true,
            pattern: None,
        },
    ];
    let kept = production::kept_patterns(&members);
    assert_eq!(kept[0], None, "probe: keeping only the matching member");
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(17)]
fn reject_keeping_a_separate_run() {
    let members = [
        production::Member {
            joins_previous: false,
            pattern: Some(0),
        },
        production::Member {
            joins_previous: false,
            pattern: None,
        },
    ];
    let kept = production::kept_patterns(&members);
    assert_eq!(kept[1], Some(0), "probe: keeping a separate run");
}

#[kani::proof]
#[kani::unwind(7)]
fn proof_admission_requires_every_fact() {
    let facts: [bool; 6] = kani::any();
    let evidence = admission::Evidence {
        process: facts[0],
        completed: facts[1],
        identities: facts[2],
        version: facts[3],
        properties: facts[4],
        source: facts[5],
    };
    let expected = facts == [true; 6];
    let actual = admission::admit(evidence);
    assert_eq!(
        actual, expected,
        "proof admission requires every verified fact"
    );
    kani::cover!(actual);
    kani::cover!(!actual);
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(1)]
fn reject_incomplete_proof_evidence() {
    let evidence = admission::Evidence {
        process: true,
        completed: false,
        identities: true,
        version: true,
        properties: true,
        source: true,
    };
    assert!(
        admission::admit(evidence),
        "probe: accepting incomplete proof evidence"
    );
}

#[kani::proof]
#[kani::unwind(25)]
fn biome_keywords_up_to_24_bytes_match_only_four_headers() {
    let bytes: [u8; 24] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let keyword = &bytes[..length];
    let expected = if keyword.starts_with(b"biome-ignore") {
        match &keyword[12..] {
            b"" => Some(biome::Suppression::NextLine),
            b"-all" => Some(biome::Suppression::WholeFile),
            b"-start" => Some(biome::Suppression::RangeStart),
            b"-end" => Some(biome::Suppression::RangeEnd),
            _ => None,
        }
    } else {
        None
    };
    let actual = biome::recognize(keyword);
    assert_eq!(
        actual, expected,
        "only four exact Biome keyword byte sequences are accepted"
    );
    if let Some(suppression) = actual {
        assert_eq!(
            suppression.name().as_bytes(),
            keyword,
            "a recognized Biome keyword keeps its name"
        );
    }
    kani::cover!(actual == Some(biome::Suppression::NextLine));
    kani::cover!(actual == Some(biome::Suppression::WholeFile));
    kani::cover!(actual == Some(biome::Suppression::RangeStart));
    kani::cover!(actual == Some(biome::Suppression::RangeEnd));
    kani::cover!(actual.is_none());
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(25)]
fn reject_a_biome_marker_prefix_in_a_longer_word() {
    assert!(
        biome::recognize(b"biome-ignoreish").is_some(),
        "probe: protecting a Biome marker prefix"
    );
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(25)]
fn reject_an_unknown_biome_suppression_keyword() {
    assert!(
        biome::recognize(b"biome-ignore-next").is_some(),
        "probe: protecting an unknown Biome suppression keyword"
    );
}

#[kani::proof]
#[kani::unwind(1)]
fn tsx_goals_cover_the_complete_lookahead_table() {
    use tsx::{AfterName, ConstraintStart, Goal};
    let choice: u8 = kani::any();
    kani::assume(choice < 7);
    let after = match choice {
        0 => AfterName::Comma,
        1 => AfterName::Equals,
        2 => AfterName::Extends(ConstraintStart::Equals),
        3 => AfterName::Extends(ConstraintStart::CloseAngle),
        4 => AfterName::Extends(ConstraintStart::Slash),
        5 => AfterName::Extends(ConstraintStart::Other),
        _ => AfterName::Other,
    };
    let forbids_type_parameters = match after {
        AfterName::Extends(
            ConstraintStart::Equals | ConstraintStart::CloseAngle | ConstraintStart::Slash,
        )
        | AfterName::Other => true,
        AfterName::Comma | AfterName::Equals | AfterName::Extends(ConstraintStart::Other) => false,
    };
    let actual = tsx::goal(after);
    assert_eq!(
        actual == Goal::TypeParameters,
        !forbids_type_parameters,
        "TSX goal matches the complete lookahead decision table"
    );
    kani::cover!(actual == Goal::TypeParameters);
    kani::cover!(actual == Goal::Jsx);
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(1)]
fn reject_type_parameters_for_a_jsx_attribute() {
    let goal = tsx::goal(tsx::AfterName::Extends(tsx::ConstraintStart::Equals));
    assert!(
        goal == tsx::Goal::TypeParameters,
        "probe: reading a JSX attribute as a type constraint"
    );
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(1)]
fn reject_jsx_for_a_disambiguating_comma() {
    let goal = tsx::goal(tsx::AfterName::Comma);
    assert!(
        goal == tsx::Goal::Jsx,
        "probe: reading a type parameter comma as JSX"
    );
}

fn specified_unicode_escape(bytes: &[u8]) -> Option<(usize, u32)> {
    const PREFIX: &[u8] = b"\\u";
    const FIXED_HEX_DIGITS: usize = 4;
    const HEX_LETTER_OFFSET: u8 = 10;
    const BITS_PER_HEX_DIGIT: usize = 4;
    const MAXIMUM_SCALAR: u64 = 0x10ffff;
    const SURROGATES: std::ops::RangeInclusive<u64> = 0xd800..=0xdfff;
    if !bytes.starts_with(PREFIX) {
        return None;
    }
    let (digits, width) = if bytes.get(PREFIX.len()) == Some(&b'{') {
        let start = PREFIX.len() + 1;
        let close = bytes[start..].iter().position(|byte| *byte == b'}')? + start;
        (&bytes[start..close], close + 1)
    } else {
        let end = PREFIX.len() + FIXED_HEX_DIGITS;
        (bytes.get(PREFIX.len()..end)?, end)
    };
    if digits.is_empty() {
        return None;
    }
    let mut value = 0u64;
    for (index, byte) in digits.iter().enumerate() {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + HEX_LETTER_OFFSET,
            b'A'..=b'F' => byte - b'A' + HEX_LETTER_OFFSET,
            _ => return None,
        };
        value += u64::from(digit) << (BITS_PER_HEX_DIGIT * (digits.len() - index - 1));
    }
    if value > MAXIMUM_SCALAR || SURROGATES.contains(&value) {
        return None;
    }
    Some((width, value as u32))
}

#[kani::proof]
#[kani::unwind(13)]
fn unicode_escape_prefixes_up_to_12_bytes_match_scalar_syntax() {
    let bytes: [u8; 12] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let prefix = &bytes[..length];
    let expected = specified_unicode_escape(prefix);
    let actual = tsx::unicode_escape(prefix).map(|escape| (escape.width(), escape.scalar() as u32));
    assert_eq!(
        actual, expected,
        "Unicode escape decoding matches the bounded scalar specification"
    );
    kani::cover!(actual.is_some());
    kani::cover!(actual.is_none());
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(13)]
fn reject_a_surrogate_identifier_escape() {
    assert!(
        tsx::unicode_escape(b"\\u{d800}").is_some(),
        "probe: accepting a surrogate identifier escape"
    );
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(13)]
fn reject_an_out_of_range_identifier_escape() {
    assert!(
        tsx::unicode_escape(b"\\u{110000}").is_some(),
        "probe: accepting an out-of-range identifier escape"
    );
}

const MODEL_SHA1_WIDTH: usize = 40;
const MODEL_SHA256_WIDTH: usize = 64;
const MODEL_PIN_BOUND: usize = 65;
const MODEL_REF_BOUND: usize = 24;

fn specified_pin(bytes: &[u8]) -> bool {
    matches!(bytes.len(), MODEL_SHA1_WIDTH | MODEL_SHA256_WIDTH)
        && bytes
            .iter()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F'))
}

fn specified_action_ref(bytes: &[u8]) -> bool {
    let mut valid = !bytes.is_empty() && bytes != b"@";
    for i in 0..bytes.len() {
        let here = bytes[i];
        valid &=
            here > b' ' && !matches!(here, 127 | b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\');
        if here == b'.' || here == b'/' {
            valid &= i != 0 && i + 1 != bytes.len();
        }
        if i + 1 < bytes.len() {
            valid &= !matches!(
                (here, bytes[i + 1]),
                (b'.', b'.') | (b'@', b'{') | (b'/', b'/') | (b'/', b'.')
            );
        }
        if i + 5 <= bytes.len() && (i + 5 == bytes.len() || bytes[i + 5] == b'/') {
            valid &= !(here == b'.'
                && bytes[i + 1] == b'l'
                && bytes[i + 2] == b'o'
                && bytes[i + 3] == b'c'
                && bytes[i + 4] == b'k');
        }
    }
    valid
}

fn specified_version(bytes: &[u8]) -> bool {
    let mut allowed = true;
    let mut after_separator = true;
    let mut after_v = false;
    let mut numeric = false;
    for &ch in bytes {
        numeric |= (after_separator || after_v) && ch.is_ascii_digit();
        after_v = after_separator && ch == b'v';
        after_separator = allowed && matches!(ch, b'-' | b'/');
        allowed &= ch.is_ascii_alphanumeric() || matches!(ch, b'_' | b'-');
    }
    numeric && specified_action_ref(bytes)
}

fn specified_parts(text: &[u8]) -> (&[u8], &[u8]) {
    let mut position = 0;
    if text.starts_with(b"pin") && text.get(3).is_some_and(u8::is_ascii_whitespace) {
        position = 3;
    } else if text.starts_with(b"tag") {
        let mut i = 3;
        while i < text.len() && text[i].is_ascii_whitespace() {
            i += 1;
        }
        if text.get(i) == Some(&b'=') {
            position = i + 1;
        }
    }
    while position < text.len() && text[position].is_ascii_whitespace() {
        position += 1;
    }
    let mut end = position;
    while end < text.len() && !text[end].is_ascii_whitespace() {
        end += 1;
    }
    (text, &text[position..end])
}

#[kani::proof]
#[kani::unwind(66)]
fn action_digests_up_to_65_bytes_are_full_hex_pins() {
    let bytes: [u8; MODEL_PIN_BOUND] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let input = &bytes[..length];
    let actual = pins::is_pin(input);
    assert_eq!(
        actual,
        specified_pin(input),
        "action pins require a full hexadecimal digest"
    );
    kani::cover!(actual && length == MODEL_SHA1_WIDTH);
    kani::cover!(actual && length == MODEL_SHA256_WIDTH);
    kani::cover!(!actual);
}

#[kani::proof]
#[kani::unwind(25)]
fn action_refs_up_to_24_bytes_follow_git_ref_rules() {
    let bytes: [u8; MODEL_REF_BOUND] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let input = &bytes[..length];
    let actual = pins::is_reference(input);
    assert_eq!(
        actual,
        specified_action_ref(input),
        "action references follow the bounded Git name specification"
    );
    kani::cover!(actual);
    kani::cover!(!actual);
}

#[kani::proof]
#[kani::unwind(25)]
fn action_versions_up_to_24_bytes_require_a_numeric_prefix() {
    let bytes: [u8; MODEL_REF_BOUND] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let input = &bytes[..length];
    let actual = pins::is_version_token(input);
    assert_eq!(
        actual,
        specified_version(input),
        "version tokens have numeric metadata"
    );
    kani::cover!(actual);
    kani::cover!(!actual);
}

#[kani::proof]
#[kani::unwind(25)]
fn action_annotations_up_to_24_bytes_require_metadata() {
    let bytes: [u8; MODEL_REF_BOUND] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let input = &bytes[..length];
    kani::assume(!input.first().is_some_and(u8::is_ascii_whitespace));
    kani::assume(!input.last().is_some_and(u8::is_ascii_whitespace));
    let (body, version) = specified_parts(input);
    let valid_reference: bool = kani::any();
    let valid_version: bool = kani::any();
    let actual = pins::accepts_metadata(
        input,
        |candidate| {
            assert!(
                candidate.as_ptr() == body.as_ptr() && candidate.len() == body.len(),
                "reference spans the trimmed input"
            );
            valid_reference
        },
        |candidate| {
            assert!(
                candidate.as_ptr() == version.as_ptr() && candidate.len() == version.len(),
                "version spans the first metadata word"
            );
            valid_version
        },
    );
    assert_eq!(
        actual,
        valid_reference || valid_version,
        "action annotations require a ref or version metadata"
    );
    kani::cover!(actual && valid_reference);
    kani::cover!(actual && !valid_reference);
    kani::cover!(!actual);
}

#[kani::proof]
#[kani::unwind(28)]
fn action_prefixes_require_valid_keys_paths_and_quotes() {
    let forms: [(&[u8], &[u8], bool); 8] = [
        (b"uses: owner/repo@", b" ", true),
        (b"  - uses: owner/repo@", b" ", true),
        (b"  uses: 'owner/repo@", b"' ", true),
        (b"  - uses: \"owner/repo/sub@", b"\" ", true),
        (b"  'uses': owner/repo@", b" ", true),
        (b"  \"uses\" : owner/repo@", b" ", true),
        (b"  run: owner/repo@", b" ", false),
        (b"  uses:owner/repo@", b" ", false),
    ];
    let form: usize = kani::any();
    kani::assume(form < forms.len());
    let (before, after, context) = forms[form];
    let actual = pins::action_quote(&before[..before.len() - 1]);
    let expected = context.then_some(&after[..after.len() - 1]);
    assert_eq!(actual, expected, "uses identifies the reference quote");
    kani::cover!(actual.is_none());
    kani::cover!(actual == Some(&b""[..]));
    kani::cover!(actual == Some(&b"\""[..]));
    kani::cover!(actual == Some(&b"'"[..]));
}

#[kani::proof]
#[kani::unwind(28)]
fn action_context_forms_require_their_pin_and_annotation() {
    let mut prefix: [u8; 96] = kani::any();
    let at = usize::from(kani::any::<u8>());
    kani::assume(at <= 26);
    for index in 0..at {
        kani::assume(prefix[index] != b'@');
    }
    prefix[at] = b'@';
    let long: bool = kani::any();
    let width = if long {
        MODEL_SHA256_WIDTH
    } else {
        MODEL_SHA1_WIDTH
    };
    let pin_end = at + 1 + width;
    kani::assume(!prefix[pin_end - 1].is_ascii_whitespace());
    let quote: &[u8] = if kani::any() {
        b""
    } else if kani::any() {
        b"'"
    } else {
        b"\""
    };
    if !quote.is_empty() {
        prefix[pin_end] = quote[0];
    }
    let end = pin_end + quote.len() + 1;
    prefix[end - 1] = b' ';
    let context: bool = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= MODEL_REF_BOUND);
    let mut raw: [u8; MODEL_REF_BOUND + 2] = kani::any();
    raw[0] = b'#';
    raw[1] = b' ';
    let valid_body: bool = kani::any();
    let valid_pin: bool = kani::any();
    let (action, tail) = pins::split_target(&prefix[..end]).unwrap();
    assert!(
        action.as_ptr() == prefix.as_ptr() && action.len() == at,
        "target starts at the key and ends before the digest"
    );
    let quote = context.then_some(quote);
    let actual = pins::accepts_context(
        quote,
        tail,
        &raw[..length + 2],
        |candidate| {
            assert!(
                candidate.as_ptr() == prefix[at + 1..].as_ptr() && candidate.len() == width,
                "pin covers the digest"
            );
            valid_pin
        },
        |candidate| {
            assert!(
                candidate.as_ptr() == raw[1..].as_ptr() && candidate.len() == length + 1,
                "metadata begins after the hash"
            );
            valid_body
        },
    );
    let metadata = valid_pin && valid_body;
    let expected = context && metadata;
    assert_eq!(
        actual, expected,
        "action context keeps exactly its pin metadata"
    );
    kani::cover!(actual && !long);
    kani::cover!(actual && long);
    kani::cover!(!actual && context && valid_pin && !valid_body);
    kani::cover!(!actual && context && !valid_pin && valid_body);
    kani::cover!(!actual && !context && metadata);
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(129)]
fn reject_action_metadata_without_uses() {
    assert!(
        pins::annotation(
            b"run: owner/repo@3d3c42e5aac5ba805825da76410c181273ba90b1 ",
            b"# v2"
        ),
        "probe: protecting metadata without uses"
    );
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(129)]
fn reject_action_metadata_without_a_full_pin() {
    assert!(
        pins::annotation(b"uses: owner/repo@abc1234 ", b"# v2"),
        "probe: protecting a short action pin"
    );
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(129)]
fn reject_a_bare_action_version_comment() {
    assert!(
        pins::annotation(b"", b"# v2"),
        "probe: protecting a version without action context"
    );
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(129)]
fn reject_an_action_pin_with_a_nonhex_digit() {
    assert!(
        pins::annotation(
            b"uses: owner/repo@zd3c42e5aac5ba805825da76410c181273ba90b1 ",
            b"# v2"
        ),
        "probe: protecting a nonhexadecimal action pin"
    );
}

#[kani::proof]
#[kani::unwind(25)]
fn haskell_comments_require_a_run_of_only_dashes() {
    let byte: u8 = kani::any();
    let symbolic = b"!#$%&*+./<=>?@\\^|-~:".contains(&byte);
    assert_eq!(
        haskell::ascii_symbol(byte),
        symbolic,
        "ASCII symbols match the Haskell operator alphabet"
    );
    let bytes: [u8; 24] = kani::any();
    let length = bounded_index(bytes.len());
    let run = &bytes[..length];
    let mut dashes = 0;
    for index in 0..length {
        if bytes[index] == b'-' {
            dashes += 1;
        }
    }
    let actual = haskell::opens_comment(run);
    assert_eq!(
        actual,
        dashes > 1 && dashes == length,
        "only isolated dash runs open Haskell comments"
    );
    kani::cover!(actual && length == 2);
    kani::cover!(actual && length > 2);
    kani::cover!(!actual && run == b"<--");
    kani::cover!(!actual && run == b"-->");
    kani::cover!(!actual && run == "--⊕".as_bytes());
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(4)]
fn reject_removal_of_a_haskell_operator() {
    assert!(
        haskell::opens_comment(b"<--"),
        "probe: treating a Haskell operator as a line comment"
    );
}

#[kani::proof]
fn edit_validation_enforces_half_open_bounds() {
    let start: usize = kani::any();
    let end: usize = kani::any();
    let previous: usize = kani::any();
    let limit: usize = kani::any();
    let result = edits::validate_span(edits::ByteSpan::new(start, end), previous, limit);
    assert_eq!(
        result.is_ok(),
        previous <= start && start <= end && end <= limit,
        "edit spans are ordered and in bounds"
    );
    kani::cover!(result.is_ok() && previous == start && start == end && end == limit);
    kani::cover!(result.is_ok() && previous < start && start < end && end < limit);
    kani::cover!(result.is_err() && previous > start && start <= end && end <= limit);
    kani::cover!(result.is_err() && previous <= start && start > end && end <= limit);
    kani::cover!(result.is_err() && previous <= start && start <= end && end > limit);
}

#[kani::proof]
#[kani::should_panic]
fn reject_overlapping_edits() {
    assert!(
        edits::validate_span(edits::ByteSpan::new(2, 3), 3, 8).is_ok(),
        "probe: accepting overlapping edits"
    );
}

fn bounded_index(maximum: usize) -> usize {
    let index = usize::from(kani::any::<u8>());
    kani::assume(index <= maximum);
    index
}

fn bounded_edit(length: usize) -> edits::Edit {
    let start = bounded_index(length);
    let end = bounded_index(length);
    kani::assume(start <= end);
    let replacement: [u8; 4] = kani::any();
    edits::Edit {
        span: edits::ByteSpan::new(start, end),
        replacement: replacement[..bounded_index(replacement.len())].to_vec(),
    }
}

fn edit_batch(length: usize) -> [edits::Edit; 2] {
    let batch = [bounded_edit(length), bounded_edit(length)];
    kani::assume(batch[0].span.end <= batch[1].span.start);
    batch
}

fn expected_position(original: usize, changes: &[edits::Edit]) -> Option<usize> {
    let mut position = original;
    for edit in changes {
        if original >= edit.span.end {
            position -= edit.span.end - edit.span.start;
            position += edit.replacement.len();
        } else if original >= edit.span.start {
            return None;
        }
    }
    Some(position)
}

fn preserve_bytes(source: &[u8], changes: &[edits::Edit]) -> usize {
    let actual = edits::apply_edits(source, changes);
    let index = bounded_index(source.len());
    assert_eq!(
        Some(actual.len()),
        expected_position(source.len(), changes),
        "edited length includes every replacement"
    );
    if let Some(position) = expected_position(index, changes)
        && index < source.len()
    {
        assert_eq!(
            actual[position], source[index],
            "edits preserve every byte outside their spans"
        );
        kani::cover!(position > index);
        kani::cover!(position < index);
    }
    actual.len()
}

#[kani::proof]
#[kani::unwind(9)]
fn at_most_one_edit_preserves_untouched_bytes_up_to_eight() {
    let bytes: [u8; 8] = kani::any();
    let source = &bytes[..bounded_index(bytes.len())];
    assert_eq!(
        edits::apply_edits(source, &[]),
        source,
        "without edits every byte is unchanged"
    );
    let length = preserve_bytes(source, &[bounded_edit(source.len())]);
    kani::cover!(length == 0);
    kani::cover!(length == 12);
}

#[kani::proof]
#[kani::unwind(6)]
fn two_edits_preserve_untouched_bytes_up_to_eight() {
    let bytes: [u8; 8] = kani::any();
    let source = &bytes[..bounded_index(bytes.len())];
    let length = preserve_bytes(source, &edit_batch(source.len()));
    kani::cover!(length == 0);
    kani::cover!(length == 16);
}

#[kani::proof]
#[kani::unwind(4)]
fn unchanged_sections_round_trip() {
    use edits::{ByteSpan, SourceMap, SourceMapSegment};
    let before = bounded_index(8);
    let after = bounded_index(16);
    let length = bounded_index(8);
    let offset = bounded_index(length);
    let original = before + offset;
    let output = after + offset;
    let map = SourceMap {
        segments: vec![
            SourceMapSegment {
                original: ByteSpan::new(0, before),
                output: ByteSpan::new(0, after),
                exact: false,
            },
            SourceMapSegment {
                original: ByteSpan::new(before, before + length),
                output: ByteSpan::new(after, after + length),
                exact: true,
            },
            SourceMapSegment {
                original: ByteSpan::new(before + length, before + length + 1),
                output: ByteSpan::new(after + length, after + length + 1),
                exact: false,
            },
        ],
    };
    assert_eq!(
        map.original_to_output(original),
        Some(output),
        "unchanged input offsets include the edit delta"
    );
    assert_eq!(
        map.output_to_original(output),
        Some(original),
        "unchanged output offsets recover their original position"
    );
    kani::cover!(offset < length && before > after);
    kani::cover!(offset < length && before < after);
    kani::cover!(offset < length && before == after);
    kani::cover!(offset == length);
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(6)]
fn reject_a_shifted_unchanged_byte() {
    let change = edits::Edit {
        span: edits::ByteSpan::new(0, 1),
        replacement: vec![],
    };
    let actual = edits::apply_edits(b"abc", &[change]);
    assert_eq!(actual[0], b'a', "probe: keeping a byte inside a deletion");
}

#[kani::proof]
#[kani::should_panic]
#[kani::unwind(6)]
fn reject_unshifted_offsets_after_insertion() {
    let change = edits::Edit {
        span: edits::ByteSpan::new(0, 0),
        replacement: vec![b'+'],
    };
    let map = edits::SourceMap::from_edits(1, &[change]);
    assert_eq!(
        map.output_to_original(1),
        Some(1),
        "probe: ignoring a preceding insertion"
    );
}

#[kani::proof]
#[kani::unwind(4)]
fn unchanged_tails_round_trip_after_a_prefix_edit() {
    let before = bounded_index(8);
    let after = bounded_index(4);
    let tail = bounded_index(8 - before);
    let offset = bounded_index(tail);
    let edit = edits::Edit {
        span: edits::ByteSpan::new(0, before),
        replacement: vec![0; after],
    };
    let map = edits::SourceMap::from_edits(before + tail, &[edit]);
    let original = before + offset;
    let output = after + offset;
    assert_eq!(
        map.original_to_output(original),
        Some(output),
        "prefix edits preserve relative input offsets"
    );
    assert_eq!(
        map.output_to_original(output),
        Some(original),
        "prefix edits preserve relative output offsets"
    );
    kani::cover!(offset < tail && before > after);
    kani::cover!(offset < tail && before < after);
    kani::cover!(offset < tail && before == after);
    kani::cover!(offset == tail);
}

#[kani::proof]
#[kani::unwind(4)]
fn edits_on_both_sides_preserve_middle_offsets() {
    let before = 2;
    let after = bounded_index(4);
    let length = 5;
    let offset = bounded_index(length);
    let original = before + offset;
    let output = after + offset;
    let end = before + length;
    let changes = [
        edits::Edit {
            span: edits::ByteSpan::new(0, before),
            replacement: vec![0; after],
        },
        edits::Edit {
            span: edits::ByteSpan::new(end, end + 1),
            replacement: vec![0; 1],
        },
    ];
    let map = edits::SourceMap::from_edits(end + 1, &changes);
    assert_eq!(
        map.original_to_output(original),
        Some(output),
        "middle input offsets include the first edit delta"
    );
    assert_eq!(
        map.output_to_original(output),
        Some(original),
        "middle output offsets recover their input position"
    );
    kani::cover!(offset < length && before > after);
    kani::cover!(offset < length && before < after);
    kani::cover!(offset < length && before == after);
    kani::cover!(offset == length);
}
