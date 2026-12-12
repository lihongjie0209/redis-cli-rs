//! HELLO version extraction from pinned redis-cli.c cliSwitchProto.
use crate::{
    input::c_string,
    resp::Reply,
    upstream_assert::{self, Assertion},
};

/// Return the final version field, enforcing only intentional source asserts.
/// The caller retains an earlier version when this reply has no version field.
pub fn server_version(reply: &Reply) -> Option<Vec<u8>> {
    match checked_server_version(reply) {
        Ok(version) => version,
        Err(assertion) => upstream_assert::fail(assertion),
    }
}

fn checked_server_version(reply: &Reply) -> Result<Option<Vec<u8>>, Assertion> {
    let (pairs, fields): (&[(Reply, Reply)], &[Reply]) = match reply {
        Reply::Map(pairs) => (pairs, &[]),
        Reply::Array(fields) | Reply::Set(fields) | Reply::Push(fields) => (&[], fields),
        _ => (&[], &[]),
    };
    let mut elements = pairs
        .iter()
        .flat_map(|(key, value)| [key, value])
        .chain(fields.iter());
    let mut version = None;
    while let (Some(key), Some(value)) = (elements.next(), elements.next()) {
        let Reply::Bulk(key) = key else {
            return Err(Assertion {
                expression: c"reply->element[i]->type == REDIS_REPLY_STRING",
                file: c"redis-cli.c",
                line: 1721,
                function: c"cliSwitchProto",
            });
        };
        if c_string(key) == b"version" {
            let Reply::Bulk(value) = value else {
                return Err(Assertion {
                    expression: c"reply->element[i + 1]->type == REDIS_REPLY_STRING",
                    file: c"redis-cli.c",
                    line: 1724,
                    function: c"cliSwitchProto",
                });
            };
            version = Some(c_string(value).to_vec());
        }
    }
    Ok(version)
}

#[cfg(test)]
mod tests {
    use crate::resp::Reply;
    use crate::upstream_assert::Assertion;
    fn bulk(value: &[u8]) -> Reply {
        Reply::Bulk(value.to_vec())
    }
    #[test]
    fn source_pair_shapes_and_intentional_assertions() {
        let key = Assertion {
            expression: c"reply->element[i]->type == REDIS_REPLY_STRING",
            file: c"redis-cli.c",
            line: 1721,
            function: c"cliSwitchProto",
        };
        let value = Assertion {
            expression: c"reply->element[i + 1]->type == REDIS_REPLY_STRING",
            file: c"redis-cli.c",
            line: 1724,
            function: c"cliSwitchProto",
        };
        for reply in [
            Reply::Array(vec![Reply::Simple(b"version".to_vec()), bulk(b"8")]),
            Reply::Set(vec![Reply::Integer(1), bulk(b"8")]),
            Reply::Push(vec![Reply::Nil, bulk(b"8")]),
            Reply::Map(vec![(Reply::Integer(1), bulk(b"8"))]),
        ] {
            assert_eq!(super::checked_server_version(&reply), Err(key));
        }
        for reply in [
            Reply::Array(vec![bulk(b"version"), Reply::Simple(b"8".to_vec())]),
            Reply::Set(vec![bulk(b"version"), Reply::Integer(1)]),
            Reply::Push(vec![bulk(b"version"), Reply::Nil]),
            Reply::Map(vec![(bulk(b"version"), Reply::Boolean(true))]),
        ] {
            assert_eq!(super::checked_server_version(&reply), Err(value));
        }
    }
    #[test]
    fn source_complete_pairs_only_c_strings_and_last_version_wins() {
        let fields = vec![
            bulk(b"version\0suffix"),
            bulk(b"7.0\0suffix"),
            bulk(b"unknown"),
            Reply::Nil,
            bulk(b"version"),
            bulk(b"\xff8\0suffix"),
            Reply::Integer(123),
        ];
        for reply in [
            Reply::Array(fields.clone()),
            Reply::Set(fields.clone()),
            Reply::Push(fields),
        ] {
            assert_eq!(
                super::checked_server_version(&reply),
                Ok(Some(b"\xff8".to_vec()))
            );
        }
        assert_eq!(
            super::checked_server_version(&Reply::Map(vec![(bulk(b"version"), bulk(b""))])),
            Ok(Some(Vec::new()))
        );
        for reply in [
            Reply::Array(vec![bulk(b"version")]),
            Reply::Set(vec![Reply::Integer(1)]),
            Reply::Push(vec![Reply::Nil]),
            Reply::Integer(3),
            Reply::Error(b"ERR".to_vec()),
            Reply::Bulk(b"version".to_vec()),
            Reply::Nil,
        ] {
            assert_eq!(super::checked_server_version(&reply), Ok(None));
        }
        assert_eq!(
            super::checked_server_version(&Reply::Array(vec![
                bulk(b"version"),
                bulk(b"8"),
                bulk(b"version")
            ])),
            Ok(Some(b"8".to_vec()))
        );
        assert_eq!(
            super::checked_server_version(&Reply::Map(vec![
                (bulk(b"version"), bulk(b"7")),
                (bulk(b"version"), bulk(b"8"))
            ])),
            Ok(Some(b"8".to_vec()))
        );
    }
}
