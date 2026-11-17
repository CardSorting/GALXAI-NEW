// [LAYER: INFRASTRUCTURE]
//! SSRF and DNS safety validation for tenant-supplied custom provider endpoints.

use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};

use crate::domain::types::FabricError;

fn is_forbidden_ip(ip: IpAddr, allow_loopback_http: bool) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let oct = v4.octets();
            let is_cgnat = oct[0] == 100 && (oct[1] & 0b1100_0000) == 64;
            let is_benchmark = oct[0] == 198 && (oct[1] == 18 || oct[1] == 19);
            let is_zero_net = oct[0] == 0;
            v4.is_unspecified()
                || v4.is_link_local()
                || v4.is_private()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_documentation()
                || is_cgnat
                || is_benchmark
                || is_zero_net
                || (v4.is_loopback() && !allow_loopback_http)
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_forbidden_ip(IpAddr::V4(mapped), false);
            }
            let segs = v6.segments();
            // Block NAT64 (64:ff9b::/96), IPv4-translated (::ffff:0:0/96 & ::ffff:0:0:0/96), 6to4 (2002::/16), Teredo (2001:0000::/32)
            let is_nat64 = segs[0] == 0x0064 && segs[1] == 0xff9b;
            let is_v4_compat = !v6.is_unspecified()
                && !v6.is_loopback()
                && segs[0] == 0
                && segs[1] == 0
                && segs[2] == 0
                && segs[3] == 0
                && segs[4] == 0
                && segs[5] == 0;
            let is_v4_trans = (segs[0] == 0
                && segs[1] == 0
                && segs[2] == 0
                && segs[3] == 0
                && segs[4] == 0xffff
                && segs[5] == 0)
                || (segs[0] == 0
                    && segs[1] == 0
                    && segs[2] == 0
                    && segs[3] == 0xffff
                    && segs[4] == 0
                    && segs[5] == 0);
            let is_6to4 = segs[0] == 0x2002;
            let is_teredo = segs[0] == 0x2001 && segs[1] == 0x0000;
            if is_nat64 || is_v4_compat || is_v4_trans {
                let embedded = Ipv4Addr::new(
                    (segs[6] >> 8) as u8,
                    (segs[6] & 0xff) as u8,
                    (segs[7] >> 8) as u8,
                    (segs[7] & 0xff) as u8,
                );
                return is_forbidden_ip(IpAddr::V4(embedded), false);
            }
            let is_ula = (segs[0] & 0xfe00) == 0xfc00;
            let is_link_local = (segs[0] & 0xffc0) == 0xfe80;
            let is_doc = segs[0] == 0x2001 && segs[1] == 0x0db8;
            v6.is_unspecified()
                || v6.is_multicast()
                || is_ula
                || is_link_local
                || is_doc
                || is_6to4
                || is_teredo
                || (v6.is_loopback() && !allow_loopback_http)
        }
    }
}

/// Validates a tenant-supplied custom provider endpoint against SSRF and cleartext key leakage.
pub fn validate_provider_endpoint(
    endpoint: &str,
    allow_loopback_http: bool,
) -> Result<(), FabricError> {
    let trimmed = endpoint.trim();
    let (is_http, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (false, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (true, r)
    } else {
        return Err(FabricError::BadRequest(
            "provider endpoint must use https:// (or loopback http:// in local mode)".to_string(),
        ));
    };

    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(FabricError::BadRequest(
            "invalid provider endpoint authority".to_string(),
        ));
    }

    let host_raw = if let Some(after_open) = authority.strip_prefix('[') {
        let Some((bracketed, rest_after)) = after_open.split_once(']') else {
            return Err(FabricError::BadRequest(
                "invalid IPv6 bracket authority in provider endpoint".to_string(),
            ));
        };
        if !rest_after.is_empty() {
            let valid_port = rest_after
                .strip_prefix(':')
                .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
            if !valid_port {
                return Err(FabricError::BadRequest(
                    "invalid port syntax after IPv6 host".to_string(),
                ));
            }
        }
        bracketed
    } else if authority.matches(':').count() > 1 {
        return Err(FabricError::BadRequest(
            "IPv6 host literals must be enclosed in brackets".to_string(),
        ));
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let host_lower = host_raw.trim_end_matches('.').to_ascii_lowercase();
    if host_lower.is_empty() {
        return Err(FabricError::BadRequest(
            "provider endpoint missing host".to_string(),
        ));
    }

    let is_loopback_name = matches!(host_lower.as_str(), "localhost" | "127.0.0.1" | "::1");
    if is_http && !(allow_loopback_http && is_loopback_name) {
        return Err(FabricError::BadRequest(
            "cleartext http:// provider endpoints are forbidden; use https://".to_string(),
        ));
    }
    if is_loopback_name && !allow_loopback_http {
        return Err(FabricError::BadRequest(
            "loopback provider endpoints are forbidden by SSRF policy".to_string(),
        ));
    }

    if host_lower == "metadata.google.internal"
        || host_lower == "metadata"
        || host_lower.ends_with(".internal")
        || host_lower.ends_with(".local")
        || host_lower.ends_with(".localhost")
    {
        return Err(FabricError::BadRequest(
            "provider endpoint host is blocked by SSRF policy".to_string(),
        ));
    }

    if host_lower.contains('%') {
        return Err(FabricError::BadRequest(
            "provider endpoint IPv6 zone IDs are blocked by SSRF policy".to_string(),
        ));
    }

    // Reject single-integer, hex/octal dotted, or shorthand numeric IPv4 obfuscation
    // (e.g. 2130706433, 0x7f000001, 0177.0.0.1, 0x7f.0.0.1, 127.1).
    let numeric_dot_host = !host_lower.is_empty()
        && host_lower.split('.').all(|seg| {
            !seg.is_empty() && (seg.chars().all(|c| c.is_ascii_digit()) || seg.starts_with("0x"))
        });
    if host_lower.starts_with("0x")
        || (numeric_dot_host && host_lower.parse::<IpAddr>().is_err())
        || (numeric_dot_host
            && host_lower
                .split('.')
                .any(|seg| (seg.len() > 1 && seg.starts_with('0')) || seg.starts_with("0x")))
    {
        return Err(FabricError::BadRequest(
            "obfuscated numeric provider endpoint host is blocked by SSRF policy".to_string(),
        ));
    }

    if let Ok(ip) = host_lower.parse::<IpAddr>() {
        if is_forbidden_ip(ip, allow_loopback_http) {
            return Err(FabricError::BadRequest(
                "provider endpoint IP address is blocked by SSRF policy".to_string(),
            ));
        }
    } else if !is_loopback_name {
        let port = if is_http { 80 } else { 443 };
        if let Ok(addrs) = (host_lower.as_str(), port).to_socket_addrs() {
            for sock in addrs {
                if is_forbidden_ip(sock.ip(), allow_loopback_http) {
                    return Err(FabricError::BadRequest(
                        "provider endpoint resolves to a forbidden private/link-local IP"
                            .to_string(),
                    ));
                }
            }
        }
    }

    Ok(())
}
