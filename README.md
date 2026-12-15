# OComment

Check, format, and remove source comments.

## Installation

```sh
cargo install ocomment --locked
```

## Usage

```sh
ocomment check .
ocomment strip --language haskell < Sample.hs
ocomment strip --stdin-filename Proof.lean < Proof.lean
```

## Documentation

[Read the documentation](docs/README.md).
See [proof and build files](docs/languages.md#checking-proofs-and-build-files) for Lean, Rocq, Agda, GitHub Actions, Dockerfile, and Makefile examples.

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the [Massachusetts Institute of Technology (MIT) license](LICENSE-MIT), at your option.
You license each contribution you submit under the same two licenses, without other terms, unless you state otherwise.
