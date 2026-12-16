---
title: Reading stored passes
weight: 4
---

`PkPassReader` reads Apple passes from a file or bytes:

```rust
use spatie_mobile_pass::apple::PkPassReader;

# let pass_path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/apple/php-reference.pkpass");
let reader = PkPassReader::from_file(pass_path)?;
let bytes = std::fs::read(pass_path)?;
let same_pass = PkPassReader::from_bytes(&bytes)?;
# assert_eq!(reader.pass_properties(), same_pass.pass_properties());
# assert!(reader.contains_file("pass.json"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

Here `pass_path` is the path to your saved `.pkpass` file. The doctest uses the package's checked-in sample archive.

Once you have a reader, call:

- `containing_files()` for the archive filenames
- `contains_file(name)` to check for an entry
- `file_content(name)` for the raw bytes of an entry
- `manifest_properties()` for the manifest JSON
- `manifest_property(key)` for a manifest value
- `pass_properties()` for `pass.json`
- `pass_property(key)` for a pass value
- `to_content()` for a combined JSON representation
- `builder()` to hydrate an Apple builder from the pass JSON

Parsing doesn't establish trust. Use `verify_integrity()` to check the manifest hashes, `verify_signature(&trust_store)` to verify the detached PKCS#7 signature against your OpenSSL trust store, or `verify(&trust_store)` for both.

The reader enforces archive limits and rejects unsafe entry names. Use `with_limits()` with an `ArchiveLimits` value if your application needs different limits.

In tests, inspect the parsed fields and manifest rather than comparing opaque ZIP bytes. The signature and ZIP metadata can change even when the pass's visible content stays the same.
