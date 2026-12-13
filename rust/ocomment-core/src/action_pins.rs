const SHA1_WIDTH: usize = 40;
const SHA256_WIDTH: usize = 64;
const LOCK_SUFFIX: &[u8] = b".lock";

pub(crate) fn is_pin(bytes: &[u8]) -> bool {
    matches!(bytes.len(), SHA1_WIDTH | SHA256_WIDTH) && bytes.iter().all(u8::is_ascii_hexdigit)
}

pub(crate) fn is_reference(bytes: &[u8]) -> bool {
    if bytes.is_empty()
        || bytes == b"@"
        || matches!(bytes.last(), Some(b'.' | b'/'))
        || bytes.ends_with(LOCK_SUFFIX)
    {
        return false;
    }
    let mut previous = b'/';
    for (index, &byte) in bytes.iter().enumerate() {
        if byte <= b' '
            || matches!(
                byte,
                b'\x7f' | b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\'
            )
            || byte == b'.' && matches!(previous, b'.' | b'/')
            || byte == b'/' && (previous == b'/' || bytes[..index].ends_with(LOCK_SUFFIX))
            || byte == b'{' && previous == b'@'
        {
            return false;
        }
        previous = byte;
    }
    true
}

fn numeric_start(bytes: &[u8], index: usize) -> bool {
    let start = if bytes.get(index) == Some(&b'v') {
        index + 1
    } else {
        index
    };
    bytes.get(start).is_some_and(u8::is_ascii_digit)
}

pub(crate) fn is_version_token(bytes: &[u8]) -> bool {
    if !is_reference(bytes) {
        return false;
    }
    if numeric_start(bytes, 0) {
        return true;
    }
    let mut prefix = true;
    for index in 0..bytes.len() {
        let byte = bytes[index];
        if prefix && matches!(byte, b'-' | b'/') && numeric_start(bytes, index + 1) {
            return true;
        }
        prefix &= byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-');
    }
    false
}

pub(crate) fn is_annotation(bytes: &[u8]) -> bool {
    accepts_metadata(bytes.trim_ascii(), is_reference, is_version_token)
}

pub(crate) fn accepts_metadata(
    body: &[u8],
    reference: impl FnOnce(&[u8]) -> bool,
    version_token: impl FnOnce(&[u8]) -> bool,
) -> bool {
    if reference(body) {
        return true;
    }
    let version = if let Some(rest) = body.strip_prefix(b"pin")
        && rest.first().is_some_and(u8::is_ascii_whitespace)
    {
        rest.trim_ascii_start()
    } else if let Some(rest) = body.strip_prefix(b"tag")
        && let Some(value) = rest.trim_ascii_start().strip_prefix(b"=")
    {
        value.trim_ascii_start()
    } else {
        body
    };
    let end = version
        .iter()
        .position(u8::is_ascii_whitespace)
        .unwrap_or(version.len());
    version_token(&version[..end])
}

pub(crate) fn action_quote(bytes: &[u8]) -> Option<&[u8]> {
    let bytes = bytes.trim_ascii_start();
    let bytes = if let Some(rest) = bytes.strip_prefix(b"-") {
        if !rest.first().is_some_and(u8::is_ascii_whitespace) {
            return None;
        }
        rest.trim_ascii_start()
    } else {
        bytes
    };
    let colon = bytes.iter().position(|byte| *byte == b':')?;
    if !matches!(
        bytes[..colon].trim_ascii(),
        b"uses" | b"'uses'" | b"\"uses\""
    ) {
        return None;
    }
    let value = &bytes[colon + 1..];
    if !value
        .first()
        .is_some_and(|byte| matches!(byte, b' ' | b'\t'))
    {
        return None;
    }
    let value = value.trim_ascii_start();
    let (action, quote) = match value.first()? {
        b'\'' | b'"' => (&value[1..], &value[..1]),
        _ => (value, &value[..0]),
    };
    let mut slash = false;
    let mut start = 0;
    for index in 0..=action.len() {
        if index == action.len() || action[index] == b'/' {
            if matches!(&action[start..index], b"" | b"." | b"..") {
                return None;
            }
            if index < action.len() {
                slash = true;
                start = index + 1;
            }
        } else if !(action[index].is_ascii_alphanumeric()
            || matches!(action[index], b'_' | b'-' | b'.'))
        {
            return None;
        }
    }
    slash.then_some(quote)
}

pub(crate) fn split_target(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let at = bytes.iter().position(|byte| *byte == b'@')?;
    Some((&bytes[..at], bytes[at + 1..].trim_ascii_end()))
}

pub(crate) fn annotation(prefix: &[u8], raw: &[u8]) -> bool {
    let Some((action, tail)) = split_target(prefix) else {
        return false;
    };
    accepts_context(action_quote(action), tail, raw, is_pin, is_annotation)
}

pub(crate) fn accepts_context(
    quote: Option<&[u8]>,
    tail: &[u8],
    raw: &[u8],
    pin: impl FnOnce(&[u8]) -> bool,
    metadata: impl FnOnce(&[u8]) -> bool,
) -> bool {
    let Some(digest) = quote.and_then(|suffix| tail.strip_suffix(suffix)) else {
        return false;
    };
    pin(digest) && raw.strip_prefix(b"#").is_some_and(metadata)
}
