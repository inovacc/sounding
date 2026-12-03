//! HTTPS clients of the application. They trust the certificates bundled with Sounding and the
//! Windows certificate store, where a TLS-inspecting proxy (Netskope, a corporate firewall) puts
//! its own root; without the store, Lumi answered «No hay conexión con la plataforma» on such a
//! machine while other programs reached the platform (operator's photos, 2026-12-03).
//!
//! reqwest refuses to build a client when the store yields certificates and none of them parses
//! (`reqwest-0.12.28/src/async_impl/client.rs:715`). Then the client is built again with the
//! bundled certificates alone, which is what every client did before the store was added.

pub(crate) fn client(
    configure: impl Fn(reqwest::ClientBuilder) -> reqwest::ClientBuilder,
) -> reqwest::Result<reqwest::Client> {
    configure(reqwest::Client::builder())
        .build()
        .or_else(|_| {
            configure(reqwest::Client::builder())
                .tls_built_in_native_certs(false)
                .build()
        })
}

pub(crate) fn blocking(
    configure: impl Fn(reqwest::blocking::ClientBuilder) -> reqwest::blocking::ClientBuilder,
) -> reqwest::Result<reqwest::blocking::Client> {
    configure(reqwest::blocking::Client::builder())
        .build()
        .or_else(|_| {
            configure(reqwest::blocking::Client::builder())
                .tls_built_in_native_certs(false)
                .build()
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_kinds_of_client_are_built_with_the_windows_store() {
        assert!(super::client(|b| b).is_ok());
        assert!(super::blocking(|b| b).is_ok());
    }
}
