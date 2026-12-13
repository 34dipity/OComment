pub(crate) const fn ascii_symbol(byte: u8) -> bool {
    matches!(
        byte,
        b'!' | b'#'
            | b'$'
            | b'%'
            | b'&'
            | b'*'
            | b'+'
            | b'.'
            | b'/'
            | b'<'
            | b'='
            | b'>'
            | b'?'
            | b'@'
            | b'\\'
            | b'^'
            | b'|'
            | b'-'
            | b'~'
            | b':'
    )
}

pub(crate) fn opens_comment(run: &[u8]) -> bool {
    run.len() >= 2 && run.iter().all(|byte| *byte == b'-')
}
