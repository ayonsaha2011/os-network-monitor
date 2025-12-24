use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub version: String,
    pub headers: HashMap<String, String>,
    pub body_preview: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub version: String,
    pub status_code: u16,
    pub status_text: String,
    pub headers: HashMap<String, String>,
    pub body_preview: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ParsedProtocol {
    Http(HttpRequest),
    HttpResponse(HttpResponse),
    Tls,
    Dns,
    Unknown,
}

pub fn parse_http_request(payload: &[u8]) -> Option<HttpRequest> {
    let text = String::from_utf8_lossy(payload);
    let lines: Vec<&str> = text.lines().collect();

    if lines.is_empty() {
        return None;
    }

    // Parse request line (e.g., "GET /path HTTP/1.1")
    let first_line = lines[0];
    let parts: Vec<&str> = first_line.split_whitespace().collect();

    if parts.len() < 3 {
        return None;
    }

    // Check if this looks like an HTTP request
    let method = parts[0];
    if !matches!(method, "GET" | "POST" | "PUT" | "DELETE" | "HEAD" | "OPTIONS" | "PATCH" | "CONNECT" | "TRACE") {
        return None;
    }

    let path = parts[1].to_string();
    let version = parts[2].to_string();

    if !version.starts_with("HTTP/") {
        return None;
    }

    // Parse headers
    let mut headers = HashMap::new();
    let mut body_start = 0;

    for (i, line) in lines.iter().enumerate().skip(1) {
        if line.is_empty() {
            body_start = i + 1;
            break;
        }

        if let Some(colon_pos) = line.find(':') {
            let key = line[..colon_pos].trim().to_string();
            let value = line[colon_pos + 1..].trim().to_string();
            headers.insert(key, value);
        }
    }

    // Get body preview (first 200 chars)
    let body_preview = if body_start < lines.len() {
        let body_lines: Vec<&str> = lines[body_start..].iter().take(5).copied().collect();
        let body_text = body_lines.join("\n");
        if body_text.len() > 200 {
            Some(format!("{}...", &body_text[..200]))
        } else if !body_text.is_empty() {
            Some(body_text)
        } else {
            None
        }
    } else {
        None
    };

    Some(HttpRequest {
        method: method.to_string(),
        path,
        version,
        headers,
        body_preview,
    })
}

pub fn parse_http_response(payload: &[u8]) -> Option<HttpResponse> {
    let text = String::from_utf8_lossy(payload);
    let lines: Vec<&str> = text.lines().collect();

    if lines.is_empty() {
        return None;
    }

    // Parse status line (e.g., "HTTP/1.1 200 OK")
    let first_line = lines[0];
    let parts: Vec<&str> = first_line.split_whitespace().collect();

    if parts.len() < 3 {
        return None;
    }

    let version = parts[0];
    if !version.starts_with("HTTP/") {
        return None;
    }

    let status_code = parts[1].parse::<u16>().ok()?;
    let status_text = parts[2..].join(" ");

    // Parse headers
    let mut headers = HashMap::new();
    let mut body_start = 0;

    for (i, line) in lines.iter().enumerate().skip(1) {
        if line.is_empty() {
            body_start = i + 1;
            break;
        }

        if let Some(colon_pos) = line.find(':') {
            let key = line[..colon_pos].trim().to_string();
            let value = line[colon_pos + 1..].trim().to_string();
            headers.insert(key, value);
        }
    }

    // Get body preview
    let body_preview = if body_start < lines.len() {
        let body_lines: Vec<&str> = lines[body_start..].iter().take(5).copied().collect();
        let body_text = body_lines.join("\n");
        if body_text.len() > 200 {
            Some(format!("{}...", &body_text[..200]))
        } else if !body_text.is_empty() {
            Some(body_text)
        } else {
            None
        }
    } else {
        None
    };

    Some(HttpResponse {
        version: version.to_string(),
        status_code,
        status_text,
        headers,
        body_preview,
    })
}

pub fn detect_protocol(payload: &[u8], port: u16) -> ParsedProtocol {
    if payload.is_empty() {
        return ParsedProtocol::Unknown;
    }

    // Check for TLS/SSL handshake (starts with 0x16 for handshake)
    if payload.len() > 5 && payload[0] == 0x16 && payload[1] == 0x03 {
        return ParsedProtocol::Tls;
    }

    // Check for HTTP on common ports or by content
    if port == 80 || port == 8080 || port == 8000 {
        if let Some(req) = parse_http_request(payload) {
            return ParsedProtocol::Http(req);
        }
        if let Some(resp) = parse_http_response(payload) {
            return ParsedProtocol::HttpResponse(resp);
        }
    }

    // Try parsing as HTTP anyway if it looks like text
    if payload.iter().take(100).all(|&b| b.is_ascii_graphic() || b.is_ascii_whitespace()) {
        if let Some(req) = parse_http_request(payload) {
            return ParsedProtocol::Http(req);
        }
        if let Some(resp) = parse_http_response(payload) {
            return ParsedProtocol::HttpResponse(resp);
        }
    }

    // DNS is on port 53
    if port == 53 {
        return ParsedProtocol::Dns;
    }

    ParsedProtocol::Unknown
}

pub fn get_payload_preview(payload: &[u8], max_len: usize) -> String {
    if payload.is_empty() {
        return String::from("(empty)");
    }

    // Check if payload is mostly printable ASCII
    let printable_count = payload.iter().take(100).filter(|&&b| b >= 32 && b < 127).count();
    let is_text = printable_count > 80; // More than 80% printable

    if is_text {
        let text = String::from_utf8_lossy(payload);
        let preview = text.chars().take(max_len).collect::<String>();
        if text.len() > max_len {
            format!("{}...", preview)
        } else {
            preview
        }
    } else {
        // Show hex preview for binary data
        let hex_bytes: Vec<String> = payload.iter().take(max_len / 3).map(|b| format!("{:02x}", b)).collect();
        if payload.len() > max_len / 3 {
            format!("{}...", hex_bytes.join(" "))
        } else {
            hex_bytes.join(" ")
        }
    }
}
