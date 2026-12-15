use anyhow::{Context, Result, bail};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
};

pub(super) struct ObjectBatch<'a> {
    root: &'a Path,
    option: &'static str,
    process: Option<(Child, BufReader<ChildStdout>)>,
}

impl<'a> ObjectBatch<'a> {
    pub(super) fn new(root: &'a Path, option: &'static str) -> Self {
        Self {
            root,
            option,
            process: None,
        }
    }

    pub(super) fn size(&mut self, object: &str) -> Result<u64> {
        self.request(object).map(|(size, _)| size)
    }

    pub(super) fn blob(&mut self, object: &str, expected: Option<u64>) -> Result<Vec<u8>> {
        let (size, output) = self.request(object)?;
        if expected.is_some_and(|bytes| bytes != size) {
            bail!("staged blob size changed between git cat-file queries");
        }
        let mut bytes = Vec::new();
        if output.take(size).read_to_end(&mut bytes)? as u64 != size {
            bail!("truncated git cat-file blob");
        }
        let mut separator = [0];
        output.read_exact(&mut separator)?;
        if separator != *b"\n" {
            bail!("invalid git cat-file separator");
        }
        Ok(bytes)
    }

    fn request(&mut self, object: &str) -> Result<(u64, &mut BufReader<ChildStdout>)> {
        if self.process.is_none() {
            let mut child = Command::new("git")
                .current_dir(self.root)
                .args(["cat-file", self.option])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .context("cannot start git cat-file")?;
            let output = BufReader::new(child.stdout.take().expect("piped stdout"));
            self.process = Some((child, output));
        }
        let (child, output) = self.process.as_mut().expect("started git cat-file");
        writeln!(child.stdin.as_mut().expect("piped stdin"), "{object}")?;
        let mut header = String::new();
        output.take(128).read_line(&mut header)?;
        let size = header
            .strip_prefix(object)
            .and_then(|rest| rest.strip_prefix(" blob "))
            .and_then(|rest| rest.strip_suffix('\n'))
            .filter(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
            .context("unexpected git cat-file reply")?;
        Ok((size.parse().context("invalid staged blob size")?, output))
    }

    pub(super) fn finish(mut self) -> Result<()> {
        if let Some((child, output)) = &mut self.process {
            child.stdin.take();
            if !output.fill_buf()?.is_empty() {
                bail!("unexpected trailing git cat-file output");
            }
            if !child.wait()?.success() {
                bail!("git cat-file failed");
            }
        }
        Ok(())
    }
}

impl Drop for ObjectBatch<'_> {
    fn drop(&mut self) {
        if let Some((child, _)) = &mut self.process
            && !matches!(child.try_wait(), Ok(Some(_)))
        {
            child.stdin.take();
            let stop = child.kill();
            let wait = child.wait().map(drop);
            report_cleanup(&mut std::io::stderr().lock(), stop, wait);
        }
    }
}

fn report_cleanup(sink: &mut impl Write, stop: std::io::Result<()>, wait: std::io::Result<()>) {
    for (action, result) in [("stop", stop), ("wait for", wait)] {
        if let Err(error) = result
            && writeln!(sink, "ocomment: cannot {action} git cat-file: {error}").is_err()
        {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Error;

    #[test]
    fn report_both_cleanup_errors_without_panicking_on_a_closed_sink() {
        let mut messages = Vec::new();
        super::report_cleanup(&mut messages, Ok(()), Ok(()));
        assert!(messages.is_empty());
        super::report_cleanup(
            &mut messages,
            Err(Error::other("termination refused")),
            Err(Error::other("wait failed")),
        );
        assert_eq!(
            messages,
            b"ocomment: cannot stop git cat-file: termination refused\n\
              ocomment: cannot wait for git cat-file: wait failed\n"
        );
        super::report_cleanup(&mut &mut [][..], Err(Error::other("stop failed")), Ok(()));
    }
}
