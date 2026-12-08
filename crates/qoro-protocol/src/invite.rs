//! Parser and builder for `qoro://join?...` deep-link / QR invite URIs.

use crate::ProtocolError;

/// Structured invitation payload for joining a Qoro server and room with one scan/tap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InviteUri {
    pub host: String,
    pub secret: String,
    pub room: String,
    pub pin: Option<String>,
}

impl InviteUri {
    /// Formats a `qoro://join?...` URI with percent-encoded query parameters.
    pub fn to_uri(&self) -> String {
        let mut out = format!(
            "qoro://join?host={}&secret={}&room={}",
            percent_encode(&self.host),
            percent_encode(&self.secret),
            percent_encode(&self.room),
        );
        if let Some(pin) = &self.pin {
            if !pin.is_empty() {
                out.push_str("&pin=");
                out.push_str(&percent_encode(pin));
            }
        }
        out
    }

    /// Parses a `qoro://join?...` URI into its fields.
    pub fn parse(uri: &str) -> Result<Self, ProtocolError> {
        let trimmed = uri.trim();
        if trimmed.len() > 1024 {
            return Err(ProtocolError::InvalidInviteUri(
                "invite URI exceeds maximum length".into(),
            ));
        }
        let rest = trimmed
            .strip_prefix("qoro://join?")
            .ok_or_else(|| ProtocolError::InvalidInviteUri("missing qoro://join? prefix".into()))?;

        let mut host: Option<String> = None;
        let mut secret: Option<String> = None;
        let mut room: Option<String> = None;
        let mut pin: Option<String> = None;

        for pair in rest.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = pair.split_once('=').ok_or_else(|| {
                ProtocolError::InvalidInviteUri(format!("malformed query segment: {pair}"))
            })?;
            let decoded = percent_decode(v)?;
            if decoded.chars().any(|c| c.is_control()) {
                return Err(ProtocolError::InvalidInviteUri(
                    "invite parameter contains control characters".into(),
                ));
            }
            match k {
                "host" => host = Some(decoded),
                "secret" => secret = Some(decoded),
                "room" => room = Some(decoded),
                "pin" if !decoded.is_empty() => pin = Some(decoded),
                _ => {}
            }
        }

        let host = host
            .filter(|s| !s.is_empty() && s.len() <= 253)
            .ok_or_else(|| {
                ProtocolError::InvalidInviteUri("missing or invalid host parameter".into())
            })?;
        let secret = secret
            .filter(|s| !s.is_empty() && s.len() <= 256)
            .ok_or_else(|| {
                ProtocolError::InvalidInviteUri("missing or invalid secret parameter".into())
            })?;
        let room = room
            .filter(|s| !s.is_empty() && s.len() <= 32)
            .ok_or_else(|| {
                ProtocolError::InvalidInviteUri("missing or invalid room parameter".into())
            })?;
        if let Some(ref p) = pin {
            if p.len() > 64 {
                return Err(ProtocolError::InvalidInviteUri(
                    "pin exceeds maximum length".into(),
                ));
            }
        }

        Ok(Self {
            host,
            secret,
            room,
            pin,
        })
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    out
}

fn percent_decode(input: &str) -> Result<String, ProtocolError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(ProtocolError::InvalidInviteUri(
                    "truncated percent encoding".into(),
                ));
            }
            let hex_str = std::str::from_utf8(&bytes[i + 1..i + 3]).map_err(|_| {
                ProtocolError::InvalidInviteUri("invalid percent-encoded utf8".into())
            })?;
            let val = u8::from_str_radix(hex_str, 16).map_err(|_| {
                ProtocolError::InvalidInviteUri("invalid hex in percent encoding".into())
            })?;
            out.push(val);
            i += 3;
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out)
        .map_err(|_| ProtocolError::InvalidInviteUri("non-utf8 decoded parameter".into()))
}
