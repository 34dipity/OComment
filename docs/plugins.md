# Scanner plugins

OComment scanner plugins are WebAssembly components implementing `spec/ocomment-scanner.wit`.
A plugin receives source bytes and scan options and returns only comment spans and kinds.
Only the host can edit files.
The host rechecks API version, bounds, ordering, overlap, policy, and every generated edit.

The host provides no WebAssembly System Interface (WASI) imports or other host functions.
Plugins lack access to files, networks, clocks, and random data.
Each invocation receives an input-proportional fuel budget and explicit memory and instance limits.

```sh
ocomment plugin new my-scanner
cd my-scanner
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/my_scanner.wasm \
  -o my-scanner.component.wasm
```

Add local artifacts directly.
Remote artifacts require a verified digest and Sigstore identity.
Only explicit `add` or `update` commands fetch them.
Normal scans and language server sessions run offline.

```sh
ocomment plugin add ./my-scanner.component.wasm --name my-scanner
ocomment plugin add 'https://example.test/my-scanner.wasm' \
  --name my-scanner --sha256 <64-hex-digest> --identity release@example.test
ocomment plugin add 'gh:owner/repository@v1.2.3#my-scanner.wasm' \
  --name my-scanner --sha256 <64-hex-digest> --identity release@example.test
ocomment plugin add 'oci:ghcr.io/owner/my-scanner:v1#my-scanner.wasm' \
  --name my-scanner --sha256 <64-hex-digest> --identity release@example.test
ocomment plugin verify
```

`.ocomment.lock` pins the source, version, SHA-256, signature identity, API, and capabilities.
`plugin update` checks that the signature matches the pinned identity before it accepts a new digest.
Artifacts live below `.ocomment/plugins/`.
An explicit language setting or a project profile takes precedence over a plugin route.
An extension route takes precedence over bundled profiles, editor language identifiers, and automatic language detection.
Adding a built-in scanner for the extension preserves the route.

A plugin supplies comment spans and kinds.
OComment applies the policy for the detected language to the spans, including `keep_regex`, before it plans edits.
For example, a route for `rs` still applies the patterns in `[languages.rust]`.
In JSON, `read_by` names the plugin and `language` stays `unknown` because the plugin supplied the spans.
Use `check --explain` to see which pattern kept a comment.
The `ratchet` command counts the same plugin findings.

For a recognized language, the host compares plugin spans with the spans from the built-in scanner.
The host preserves any span that overlaps a protected source header or directive unless you pass `--force-protected`.
For example, classifying a GHC pragma as a block comment still preserves the pragma.
When both scanners identify the same comment, the host uses the language's layout rules.
A Haskell binding after a block comment keeps its column.
Only a matching comment can span separate code regions in a literate file.
OComment preserves the prose between regions.
Rust callers can apply the same checks with `PreparedScanner::scan_plugin_spans`.

The staged commands match profile paths from the root of the Git working tree, even when `GIT_DIR` points elsewhere.
A staged fix stops if a comment it would change spans added and unchanged lines.
The check also applies to `--index-only`.

When the configuration excludes the detected language, OComment skips the file before invoking the plugin.
For example, setting `enabled = false` under `[languages.rust]` excludes `.rs` files even if a plugin claims `rs`.
The language server checks both file detection and the editor language identifier before invoking a plugin.
If you turn off Rust, the language server leaves Rust buffers unchanged even when their filenames have a custom extension.
If the filename and content identify no language, the language server uses the editor language to select the policy for plugin spans.
When file detection and the editor select different languages with conflicting settings, the language server leaves the buffer unchanged.
An explicit `--language rust` selects the Rust scanner for the invocation.

Route a locked and enabled plugin by extension.

```toml
[plugins]
enabled = ["my-scanner"]
routes = { xyz = "my-scanner" }
memory_mib = 64
instances = 4
fuel_per_byte = 128
```
