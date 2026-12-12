//! Optional OpenSSL transport and the pinned CLI certificate identity policy.
use crate::input::c_string;

#[derive(Clone, Debug, Default)]
pub struct TlsOptions {
    pub enabled: bool,
    pub sni: Option<Vec<u8>>,
    pub cacert: Option<Vec<u8>>,
    pub cacertdir: Option<Vec<u8>>,
    pub cert: Option<Vec<u8>>,
    pub key: Option<Vec<u8>>,
    pub ciphers: Option<Vec<u8>>,
    pub ciphersuites: Option<Vec<u8>>,
    pub groups: Option<Vec<u8>>,
    pub insecure: bool,
    pub no_verify_hostname: bool,
    pub expected_peer_name: Option<Vec<u8>>,
}

pub fn parse_option(
    options: &mut TlsOptions,
    args: &[Vec<u8>],
    index: usize,
) -> Result<Option<usize>, Vec<u8>> {
    if !cfg!(feature = "tls") {
        return Ok(None);
    }
    let flag = args[index].as_slice();
    match flag {
        b"--tls" => options.enabled = true,
        b"--insecure" => options.insecure = true,
        b"--no-verify-hostname" => options.no_verify_hostname = true,
        b"--sni"
        | b"--cacert"
        | b"--cacertdir"
        | b"--cert"
        | b"--key"
        | b"--tls-ciphers"
        | b"--tls-ciphersuites"
        | b"--tls-groups"
        | b"--tls-expected-peer-name" => {
            let Some(value) = args.get(index + 1) else {
                return Ok(None);
            };
            let target = match flag {
                b"--sni" => &mut options.sni,
                b"--cacert" => &mut options.cacert,
                b"--cacertdir" => &mut options.cacertdir,
                b"--cert" => &mut options.cert,
                b"--key" => &mut options.key,
                b"--tls-ciphers" => &mut options.ciphers,
                b"--tls-ciphersuites" => &mut options.ciphersuites,
                b"--tls-groups" => &mut options.groups,
                _ => &mut options.expected_peer_name,
            };
            *target = Some(value.clone());
            return Ok(Some(index + 2));
        }
        _ => return Ok(None),
    }
    Ok(Some(index + 1))
}

impl TlsOptions {
    pub fn validate(&self) -> Result<Vec<u8>, Vec<u8>> {
        let Some(names) = &self.expected_peer_name else {
            return Ok(Vec::new());
        };
        if self.no_verify_hostname {
            return Err(b"Options --tls-expected-peer-name and --no-verify-hostname are mutually exclusive.\n".to_vec());
        }
        if self.insecure {
            return Err(
                b"Option --insecure cannot be combined with --tls-expected-peer-name.\n".to_vec(),
            );
        }
        let count = validate_names(names).map_err(|message| {
            [
                b"Invalid --tls-expected-peer-name: ".as_slice(),
                message.as_bytes(),
                b".\n",
            ]
            .concat()
        })?;
        if count == 0 {
            return Ok(Vec::new());
        }
        Ok(format!("Warning: --tls-expected-peer-name has {count} entr{} beginning with a dot; such an entry is a parent-domain pattern that matches any subdomain at any depth, not a single host.\n",if count==1{"y"}else{"ies"}).into_bytes())
    }
}
fn validate_names(names: &[u8]) -> Result<usize, &'static str> {
    let names = c_string(names);
    if names
        .iter()
        .any(|byte| matches!(byte, b'\t' | b'\n' | b'\r' | 11 | 12))
    {
        return Err(
            "expected peer names must not contain whitespace other than spaces separating names",
        );
    }
    let tokens = names
        .split(|byte| *byte == b' ')
        .filter(|token| !token.is_empty())
        .collect::<Vec<_>>();
    if tokens.is_empty() {
        return Err("expected peer names contain no usable name");
    }
    if tokens.len() > 1 && tokens.iter().any(|token| ip_literal(token).is_some()) {
        return Err("an IP address must be the only expected peer name");
    }
    Ok(tokens
        .iter()
        .filter(|token| token.starts_with(b"."))
        .count())
}
fn ip_literal(value: &[u8]) -> Option<std::net::IpAddr> {
    std::str::from_utf8(value)
        .ok()?
        .trim_matches(['[', ']'])
        .parse()
        .ok()
}

#[cfg(feature = "tls")]
mod transport {
    use super::*;
    use foreign_types::{ForeignType, ForeignTypeRef};
    use openssl::ssl::{Ssl, SslContextBuilder, SslMethod, SslOptions, SslStream, SslVerifyMode};
    use openssl::x509::verify::X509CheckFlags;
    use std::ffi::CString;
    use std::io::{self, Read, Write};
    use std::sync::{Arc, Mutex, OnceLock};

    unsafe extern "C" {
        fn X509_VERIFY_PARAM_add1_host(
            param: *mut openssl_sys::X509_VERIFY_PARAM,
            name: *const libc::c_char,
            len: usize,
        ) -> libc::c_int;
    }
    type BioCallback = unsafe extern "C" fn(
        *mut openssl_sys::BIO,
        libc::c_int,
        *const libc::c_char,
        libc::c_int,
        libc::c_long,
        libc::c_long,
    ) -> libc::c_long;
    unsafe extern "C" {
        fn BIO_set_callback(bio: *mut openssl_sys::BIO, callback: Option<BioCallback>);
        fn BIO_set_callback_arg(bio: *mut openssl_sys::BIO, arg: *mut libc::c_char);
        fn BIO_get_callback_arg(bio: *const openssl_sys::BIO) -> *mut libc::c_char;
    }
    // The legacy callback preserves the raw read count (-1 versus 0), unlike
    // the newer callback's boolean result. No private openssl crate layout is
    // accessed: callback_arg holds only an encoded EOF bit, never a pointer
    // that is dereferenced or freed. Its data slot remains owned by SslStream.
    unsafe extern "C" fn socket_eof_callback(
        bio: *mut openssl_sys::BIO,
        operation: libc::c_int,
        _data: *const libc::c_char,
        argument: libc::c_int,
        _number: libc::c_long,
        result: libc::c_long,
    ) -> libc::c_long {
        const RETURN: libc::c_int = 0x80;
        const READ: libc::c_int = 2;
        const CTRL: libc::c_int = 6;
        if operation & RETURN == 0 {
            return 1;
        }
        if operation == READ | RETURN && argument > 0 {
            let flag = if result == 0 {
                std::ptr::without_provenance_mut(1)
            } else {
                std::ptr::null_mut()
            };
            // SAFETY: OpenSSL invokes this callback with its live BIO. The
            // callback argument is our unused, non-owning integer state slot.
            unsafe {
                BIO_set_callback_arg(bio, flag);
            }
        }
        if operation == CTRL | RETURN && argument == openssl_sys::BIO_CTRL_EOF {
            // SAFETY: the live BIO's callback argument was initialized below.
            return i64::from(unsafe { BIO_get_callback_arg(bio) }.addr() == 1) as libc::c_long;
        }
        result
    }
    pub(super) fn install_socket_eof<S>(stream: &SslStream<S>) {
        // SAFETY: SslStream owns the BIO and installs no callback of its own.
        // rBIO and wBIO are the same custom BIO; SSL frees it with the stream.
        unsafe {
            let bio = openssl_sys::SSL_get_rbio(stream.ssl().as_ptr());
            BIO_set_callback_arg(bio, std::ptr::null_mut());
            BIO_set_callback(bio, Some(socket_eof_callback));
        }
    }

    fn tls_error(message: &str) -> io::Error {
        io::Error::other(format!("TLS: {message}"))
    }
    fn terminated(value: &[u8]) -> CString {
        // c_string contains no NUL. from_vec_unchecked avoids any lossy path conversion.
        // SAFETY: CString adds the terminator and the byte view has no interior NUL.
        unsafe { CString::from_vec_unchecked(c_string(value).to_vec()) }
    }
    fn context(options: &TlsOptions) -> io::Result<Arc<openssl::ssl::SslContext>> {
        static CONTEXT: OnceLock<Mutex<Option<Arc<openssl::ssl::SslContext>>>> = OnceLock::new();
        let mut cached = CONTEXT
            .get_or_init(|| Mutex::new(None))
            .lock()
            .map_err(|_| tls_error("Failed to create SSL_CTX"))?;
        if let Some(context) = &*cached {
            return Ok(context.clone());
        }
        let mut builder = SslContextBuilder::new(SslMethod::tls_client())
            .map_err(|_| tls_error("Failed to create SSL_CTX"))?;
        builder.set_options(SslOptions::NO_SSLV2 | SslOptions::NO_SSLV3);
        builder.set_verify(if options.insecure {
            SslVerifyMode::NONE
        } else {
            SslVerifyMode::PEER
        });
        if options.cacert.is_some() || options.cacertdir.is_some() {
            let file = options.cacert.as_ref().map(|v| terminated(v));
            let directory = options.cacertdir.as_ref().map(|v| terminated(v));
            // SAFETY: builder and the optional NUL-terminated path allocations stay alive throughout the call.
            let valid = unsafe {
                openssl_sys::SSL_CTX_load_verify_locations(
                    builder.as_ptr(),
                    file.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                    directory.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                )
            };
            if valid != 1 {
                return Err(tls_error("Invalid CA Certificate File/Directory"));
            }
        } else {
            builder
                .set_default_verify_paths()
                .map_err(|_| tls_error("Failed to use default CA paths"))?;
        }
        if let Some(cert) = &options.cert {
            let cert = terminated(cert);
            // SAFETY: pointers refer to the live SSL context and certificate path.
            if unsafe {
                openssl_sys::SSL_CTX_use_certificate_chain_file(builder.as_ptr(), cert.as_ptr())
            } != 1
            {
                return Err(tls_error("Invalid client certificate"));
            }
        }
        if let Some(key) = &options.key {
            let key = terminated(key);
            // SAFETY: pointers refer to the live SSL context and private key path.
            if unsafe {
                openssl_sys::SSL_CTX_use_PrivateKey_file(
                    builder.as_ptr(),
                    key.as_ptr(),
                    openssl_sys::SSL_FILETYPE_PEM,
                )
            } != 1
            {
                return Err(tls_error("Invalid private key"));
            }
        }
        if let Some(ciphers) = &options.ciphers {
            builder
                .set_cipher_list(&String::from_utf8_lossy(c_string(ciphers)))
                .map_err(|_| tls_error("Error while configuring ciphers"))?;
        }
        if let Some(suites) = &options.ciphersuites {
            builder
                .set_ciphersuites(&String::from_utf8_lossy(c_string(suites)))
                .map_err(|_| tls_error("Error while setting cypher suites"))?;
        }
        if let Some(groups) = &options.groups {
            builder
                .set_groups_list(&String::from_utf8_lossy(c_string(groups)))
                .map_err(|_| tls_error("Error while configuring TLS groups"))?;
        }
        let context = Arc::new(builder.build());
        *cached = Some(context.clone());
        Ok(context)
    }
    pub fn connect<S: Read + Write>(
        stream: S,
        options: &TlsOptions,
        host: Option<&[u8]>,
    ) -> io::Result<SslStream<S>> {
        let context = context(options)?;
        let mut ssl = Ssl::new(&context).map_err(|_| tls_error("Failed to create SSL object"))?;
        let sni = options
            .sni
            .as_deref()
            .or_else(|| host.filter(|host| ip_literal(host).is_none()));
        if let Some(sni) = sni {
            let sni = terminated(sni);
            // SAFETY: SSL and the C string remain live; OpenSSL copies the name.
            if unsafe {
                openssl_sys::SSL_set_tlsext_host_name(ssl.as_ptr(), sni.as_ptr().cast_mut())
            } != 1
            {
                return Err(tls_error("Failed to configure SNI"));
            }
        }
        let identity = if options.insecure || options.no_verify_hostname {
            None
        } else {
            options
                .expected_peer_name
                .as_deref()
                .or(options.sni.as_deref())
                .or(host)
                .filter(|name| !c_string(name).is_empty())
        };
        if let Some(names) = identity {
            let param = ssl.param_mut();
            param.set_hostflags(X509CheckFlags::NO_PARTIAL_WILDCARDS);
            let mut first = true;
            for name in c_string(names)
                .split(|byte| *byte == b' ')
                .filter(|name| !name.is_empty())
            {
                let result = if let Some(ip) = ip_literal(name) {
                    param.set_ip(ip).is_ok()
                } else {
                    let name = terminated(name);
                    // SAFETY: the live verify parameter owns the copied expected name.
                    unsafe {
                        if first {
                            openssl_sys::X509_VERIFY_PARAM_set1_host(
                                param.as_ptr(),
                                name.as_ptr(),
                                name.as_bytes().len(),
                            ) == 1
                        } else {
                            X509_VERIFY_PARAM_add1_host(
                                param.as_ptr(),
                                name.as_ptr(),
                                name.as_bytes().len(),
                            ) == 1
                        }
                    }
                };
                if !result {
                    return Err(tls_error(
                        "Failed to set the expected peer certificate name(s)",
                    ));
                }
                first = false;
            }
            if first {
                return Err(tls_error(
                    "Failed to set the expected peer certificate name(s)",
                ));
            }
        }
        let mut stream =
            SslStream::new(ssl, stream).map_err(|_| tls_error("Failed to create SSL object"))?;
        install_socket_eof(&stream);
        if let Err(error) = stream.connect() {
            let verified = stream.ssl().verify_result();
            if let Some(identity) = identity
                && matches!(verified.as_raw(), 62 | 64)
            {
                let message = format!(
                    "{}: the server certificate does not carry the expected identity '{}'. Reissue it with that name in its Subject Alternative Name, verify a different name with --tls-expected-peer-name, or verify only the CA chain with --no-verify-hostname",
                    verified.error_string(),
                    String::from_utf8_lossy(c_string(identity))
                );
                // The reference's static diagnostic buffer is 512 bytes including NUL.
                let mut bytes = message.into_bytes();
                bytes.truncate(511);
                return Err(tls_error(&String::from_utf8_lossy(&bytes)));
            }
            let reason = error
                .ssl_error()
                .and_then(|errors| errors.errors().last())
                .and_then(|error| error.reason())
                .unwrap_or("SSL_ERROR_SYSCALL");
            return Err(io::Error::other(format!("SSL_connect failed: {reason}")));
        }
        Ok(stream)
    }
}
#[cfg(feature = "tls")]
pub use transport::connect;

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "tls")]
    #[test]
    fn custom_bio_reports_socket_style_eof_after_zero_read() {
        use foreign_types::ForeignTypeRef;
        use openssl::ssl::{Ssl, SslContextBuilder, SslMethod, SslStream};
        let context = SslContextBuilder::new(SslMethod::tls_client())
            .unwrap()
            .build();
        let ssl = Ssl::new(&context).unwrap();
        let stream = SslStream::new(ssl, std::io::Cursor::new(Vec::<u8>::new())).unwrap();
        super::transport::install_socket_eof(&stream);
        // SAFETY: the stream owns this live BIO throughout all calls; output
        // is a writable byte array. This mirrors a native socket BIO EOF oracle.
        unsafe {
            let bio = openssl_sys::SSL_get_rbio(stream.ssl().as_ptr());
            assert_eq!(
                openssl_sys::BIO_ctrl(bio, openssl_sys::BIO_CTRL_EOF, 0, std::ptr::null_mut()),
                0
            );
            let mut output = [0u8; 5];
            assert_eq!(
                openssl_sys::BIO_read(bio, output.as_mut_ptr().cast(), output.len() as i32),
                0
            );
            assert_eq!(
                openssl_sys::BIO_ctrl(bio, openssl_sys::BIO_CTRL_EOF, 0, std::ptr::null_mut()),
                1
            );
        }
    }
    #[cfg(feature = "tls")]
    #[test]
    fn custom_bio_does_not_treat_read_errors_as_eof() {
        use foreign_types::ForeignTypeRef;
        use openssl::ssl::{Ssl, SslContextBuilder, SslMethod, SslStream};
        struct FailedRead(std::io::ErrorKind);
        impl std::io::Read for FailedRead {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(self.0.into())
            }
        }
        impl std::io::Write for FailedRead {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        for kind in [
            std::io::ErrorKind::ConnectionReset,
            std::io::ErrorKind::WouldBlock,
        ] {
            let context = SslContextBuilder::new(SslMethod::tls_client())
                .unwrap()
                .build();
            let stream = SslStream::new(Ssl::new(&context).unwrap(), FailedRead(kind)).unwrap();
            super::transport::install_socket_eof(&stream);
            // SAFETY: the live stream owns this BIO and output is writable.
            unsafe {
                let bio = openssl_sys::SSL_get_rbio(stream.ssl().as_ptr());
                let mut output = [0u8; 5];
                assert_eq!(
                    openssl_sys::BIO_read(bio, output.as_mut_ptr().cast(), output.len() as i32),
                    -1
                );
                assert_eq!(
                    openssl_sys::BIO_ctrl(bio, openssl_sys::BIO_CTRL_EOF, 0, std::ptr::null_mut()),
                    0
                );
            }
        }
    }
    #[test]
    fn peer_list_validation_preserves_spaces_and_ip_exclusivity() {
        assert_eq!(validate_names(b" bad.invalid  localhost "), Ok(0));
        assert_eq!(validate_names(b".example.com"), Ok(1));
        assert_eq!(
            validate_names(b"127.0.0.1 localhost"),
            Err("an IP address must be the only expected peer name")
        );
        assert_eq!(
            validate_names(b"localhost\tother"),
            Err(
                "expected peer names must not contain whitespace other than spaces separating names"
            )
        );
    }
    #[test]
    fn contradictory_identity_options_fail_before_connect() {
        let options = TlsOptions {
            expected_peer_name: Some(b"localhost".to_vec()),
            insecure: true,
            ..TlsOptions::default()
        };
        assert_eq!(
            options.validate().unwrap_err(),
            b"Option --insecure cannot be combined with --tls-expected-peer-name.\n"
        );
    }
}
