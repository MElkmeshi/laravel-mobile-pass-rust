---
title: Requirements
weight: 3
---

This package needs Rust 1.99+ and Laravel Rust 0.3.

Apple pass signing uses OpenSSL. On Linux and macOS, install OpenSSL and its development headers before compiling the package. Windows builds compile the bundled OpenSSL source and need Perl and the MSVC C build tools. ZIP support is included through the Rust `zip` crate.

Your application must enable a Laravel database driver and run the package migrations to store passes and receive wallet callbacks.

Generating passes for Apple also requires membership of the [Apple Developer Program](https://developer.apple.com/programs/enroll).
