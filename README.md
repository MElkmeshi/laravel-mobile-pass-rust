# Generate mobile passes for iOS and Android

[![Tests](https://github.com/spatie/laravel-mobile-pass-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/spatie/laravel-mobile-pass-rust/actions/workflows/ci.yml)

Using this package you can generate mobile passes for Apple Wallet and Google Wallet. Possible use cases are boarding passes, event tickets, coupons, store cards, membership cards, and gift cards.

You can also push updates to issued passes, so they stay current on your users' devices.

Here's an example of a boarding pass that you can generate with this package.

![boarding pass](docs/images/boarding.jpg)

And here's an example of a coupon.

![coupon](docs/images/coupon.jpg)

## Try it live

The [mobile pass demo](https://mobile-pass-demo.spatie.be) shows the pass types and update flows. Generate a pass, install it on your iPhone, and push a live update to your device. The demo runs the PHP package. Its source is at [spatie/laravel-mobile-pass-demo](https://github.com/spatie/laravel-mobile-pass-demo).

This package has been made in collaboration with [Dan Johnson](https://github.com/danjohnson95).

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-mobile-pass-rust.jpg" width="419px" alt="Support Spatie" />](https://spatie.be/github-ad-click/laravel-mobile-pass-rust)

We invest a lot of resources into creating [open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We appreciate you sending us a postcard from your hometown, mentioning which of our packages you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Documentation

The [documentation](https://spatie.be/docs/laravel-mobile-pass-rust) covers installation, credentials, and generating passes with Rust 1.99+ and Laravel Rust 0.3.

Install the package with Cargo:

```bash
cargo add spatie-laravel-mobile-pass@~0.1.0
```

The crate's Rust import is `spatie_mobile_pass`. See [Installation & setup](https://spatie.be/docs/laravel-mobile-pass-rust/v1/installation-setup) for provider and database setup.

## Testing

```bash
cargo test --locked --all-targets --all-features --features laravel/database-sqlite
cargo test --locked --doc --all-features --features laravel/database-sqlite
```

The README and every Markdown guide participate in rustdoc tests. Builder examples run without wallet credentials. Workflows that need a database or external service compile without running.

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Contributing

Please see [CONTRIBUTING](CONTRIBUTING.md) for details.

## Security Vulnerabilities

Please review [our security policy](SECURITY.md) on how to report security vulnerabilities.

## Credits

- [Dan Johnson](https://github.com/danjohnson95)
- [Freek Van der Herten](https://github.com/freekmurze)
- [All Contributors](https://github.com/spatie/laravel-mobile-pass-rust/graphs/contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
