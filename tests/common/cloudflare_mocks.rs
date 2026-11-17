// [LAYER: UI]
#![allow(dead_code)]
//! Local HTTP mock servers for CmsCoordinationDO and conditional Cloudflare R2 S3 writes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Default)]
struct MockDoNamespace {
    states: HashMap<String, (u64, String)>,
    leases: HashMap<String, (String, i64)>,
    changes: Vec<(i64, String, u64, i64)>,
}

#[derive(Default)]
struct MockDoServerState {
    next_seq: i64,
    namespaces: HashMap<String, MockDoNamespace>,
}

async fn read_http_request(
    stream: &mut tokio::net::TcpStream,
) -> Option<(String, String, HashMap<String, String>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let head_end;
    loop {
        let n = stream.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            head_end = pos + 4;
            break;
        }
    }
    let head_str = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head_str.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path_and_query = parts.next().unwrap_or("").to_string();

    let mut headers = HashMap::new();
    let mut content_len = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_len = val.parse().unwrap_or(0);
            }
            headers.insert(key, val);
        }
    }

    let mut body = buf[head_end..].to_vec();
    while body.len() < content_len {
        let n = stream.read(&mut tmp).await.ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(content_len);
    Some((method, path_and_query, headers, body))
}

fn decode_query_param(raw: &str) -> String {
    let mut out = Vec::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn query_param(path_and_query: &str, name: &str) -> String {
    let Some((_, q)) = path_and_query.split_once('?') else {
        return String::new();
    };
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == name {
                return decode_query_param(v);
            }
        }
    }
    String::new()
}

async fn write_http_json(
    stream: &mut tokio::net::TcpStream,
    status: &str,
    body: serde_json::Value,
) {
    let payload = serde_json::to_vec(&body).unwrap();
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.write_all(&payload).await;
}

pub async fn spawn_mock_coordination_do(expected_secret: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state = Arc::new(Mutex::new(MockDoServerState::default()));

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let Some((method, pq, headers, body)) = read_http_request(&mut stream).await else {
                    return;
                };
                if headers.get("x-galxai-internal-secret").map(String::as_str)
                    != Some(expected_secret)
                {
                    write_http_json(
                        &mut stream,
                        "401 Unauthorized",
                        serde_json::json!({"error":"unauthorized"}),
                    )
                    .await;
                    return;
                }
                let path = pq.split('?').next().unwrap_or("");
                let rest = path.strip_prefix("/internal/coordination/").unwrap_or("");
                let (ns_raw, subpath) = rest.split_once('/').unwrap_or((rest, ""));
                let ns = decode_query_param(ns_raw);
                let subpath = format!("/{subpath}");

                if method == "GET" && subpath == "/ver" {
                    let key = query_param(&pq, "key");
                    let ver = st
                        .lock()
                        .unwrap()
                        .namespaces
                        .get(&ns)
                        .and_then(|n| n.states.get(&key))
                        .map(|(v, _)| *v)
                        .unwrap_or(0);
                    write_http_json(&mut stream, "200 OK", serde_json::json!({ "version": ver }))
                        .await;
                } else if method == "GET" && subpath == "/state" {
                    let key = query_param(&pq, "key");
                    let row = st
                        .lock()
                        .unwrap()
                        .namespaces
                        .get(&ns)
                        .and_then(|n| n.states.get(&key))
                        .cloned();
                    match row {
                        Some((version, value_b64)) => {
                            write_http_json(
                                &mut stream,
                                "200 OK",
                                serde_json::json!({
                                    "exists": true,
                                    "version": version,
                                    "value_b64": value_b64
                                }),
                            )
                            .await;
                        }
                        None => {
                            write_http_json(
                                &mut stream,
                                "200 OK",
                                serde_json::json!({
                                    "exists": false,
                                    "version": 0,
                                    "value_b64": null
                                }),
                            )
                            .await;
                        }
                    }
                } else if method == "GET" && subpath == "/changes" {
                    let since: i64 = query_param(&pq, "since").parse().unwrap_or(0);
                    let changes: Vec<serde_json::Value> = st
                        .lock()
                        .unwrap()
                        .namespaces
                        .get(&ns)
                        .map(|n| {
                            n.changes
                                .iter()
                                .filter(|(seq, _, _, _)| *seq > since)
                                .map(|(seq, key, ver, del)| {
                                    serde_json::json!({
                                        "seq": seq,
                                        "state_key": key,
                                        "version": ver,
                                        "deleted": del
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    write_http_json(
                        &mut stream,
                        "200 OK",
                        serde_json::json!({ "changes": changes }),
                    )
                    .await;
                } else if method == "POST" && subpath == "/cas" {
                    let req: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
                    let key = req["key"].as_str().unwrap_or("").to_string();
                    let expected = req["expected_ver"].as_u64();
                    let requested_next = req["next_ver"].as_u64();
                    let val_b64 = req["value_b64"].as_str().unwrap_or("").to_string();
                    let (status, resp_json) = {
                        let mut guard = st.lock().unwrap();
                        guard.next_seq += 1;
                        let seq = guard.next_seq;
                        let ns_entry = guard.namespaces.entry(ns).or_default();
                        let cur = ns_entry.states.get(&key).map(|(v, _)| *v).unwrap_or(0);
                        if expected.is_some_and(|exp| exp != cur) {
                            (
                                "409 Conflict",
                                serde_json::json!({"committed": false, "version": cur}),
                            )
                        } else {
                            let next_v =
                                requested_next.unwrap_or_else(|| cur.saturating_add(1).max(1));
                            ns_entry.states.insert(key.clone(), (next_v, val_b64));
                            ns_entry.changes.push((seq, key, next_v, 0));
                            (
                                "200 OK",
                                serde_json::json!({"committed": true, "version": next_v}),
                            )
                        }
                    };
                    write_http_json(&mut stream, status, resp_json).await;
                } else if method == "POST" && subpath == "/del" {
                    let req: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
                    let keys: Vec<String> = req["keys"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_str().map(ToString::to_string))
                                .collect()
                        })
                        .unwrap_or_default();
                    {
                        let mut guard = st.lock().unwrap();
                        for k in keys {
                            guard.next_seq += 1;
                            let seq = guard.next_seq;
                            let ns_entry = guard.namespaces.entry(ns.clone()).or_default();
                            ns_entry.states.remove(&k);
                            ns_entry.changes.push((seq, k, 0, 1));
                        }
                    }
                    write_http_json(&mut stream, "200 OK", serde_json::json!({"deleted": true}))
                        .await;
                } else if method == "POST" && subpath == "/lease/acquire" {
                    let req: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
                    let key = req["key"].as_str().unwrap_or("").to_string();
                    let owner = req["owner"].as_str().unwrap_or("").to_string();
                    let ttl = req["ttl_ms"].as_i64().unwrap_or(10_000);
                    let now_ms = chrono::Utc::now().timestamp_millis();
                    let ok = {
                        let mut guard = st.lock().unwrap();
                        let ns_entry = guard.namespaces.entry(ns).or_default();
                        let conflict = ns_entry
                            .leases
                            .get(&key)
                            .is_some_and(|(cur_o, exp)| *exp > now_ms && cur_o != &owner);
                        if conflict {
                            false
                        } else {
                            ns_entry.leases.insert(key, (owner, now_ms + ttl));
                            true
                        }
                    };
                    write_http_json(
                        &mut stream,
                        if ok { "200 OK" } else { "409 Conflict" },
                        serde_json::json!({"acquired": ok}),
                    )
                    .await;
                } else if method == "POST" && subpath == "/lease/release" {
                    let req: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
                    let key = req["key"].as_str().unwrap_or("").to_string();
                    let owner = req["owner"].as_str().unwrap_or("").to_string();
                    let released = {
                        let mut guard = st.lock().unwrap();
                        let ns_entry = guard.namespaces.entry(ns).or_default();
                        if ns_entry.leases.get(&key).is_some_and(|(o, _)| o == &owner) {
                            ns_entry.leases.remove(&key);
                            true
                        } else {
                            false
                        }
                    };
                    write_http_json(
                        &mut stream,
                        "200 OK",
                        serde_json::json!({"released": released}),
                    )
                    .await;
                } else {
                    write_http_json(
                        &mut stream,
                        "404 Not Found",
                        serde_json::json!({"error":"404"}),
                    )
                    .await;
                }
            });
        }
    });

    format!("http://{addr}")
}

#[derive(Default)]
struct MockR2BucketState {
    objects: HashMap<String, (String, Vec<u8>)>,
    ver_counter: AtomicU64,
}

pub async fn spawn_mock_conditional_r2() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state = Arc::new(Mutex::new(MockR2BucketState::default()));

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let Some((method, pq, headers, body)) = read_http_request(&mut stream).await else {
                    return;
                };
                let key = pq
                    .split('?')
                    .next()
                    .unwrap_or("")
                    .trim_start_matches('/')
                    .to_string();

                let (status, etag_hdr, resp_body): (&str, Option<String>, Vec<u8>) =
                    match method.as_str() {
                        "HEAD" => {
                            let guard = st.lock().unwrap();
                            if let Some((etag, data)) = guard.objects.get(&key) {
                                ("200 OK", Some(etag.clone()), vec![data.len() as u8])
                            } else {
                                ("404 Not Found", None, Vec::new())
                            }
                        }
                        "GET" => {
                            let guard = st.lock().unwrap();
                            if let Some((etag, data)) = guard.objects.get(&key) {
                                ("200 OK", Some(etag.clone()), data.clone())
                            } else {
                                ("404 Not Found", None, Vec::new())
                            }
                        }
                        "PUT" => {
                            let if_none = headers.get("if-none-match").map(String::as_str);
                            let if_match = headers.get("if-match").map(String::as_str);
                            let mut guard = st.lock().unwrap();
                            let existing_etag = guard.objects.get(&key).map(|(e, _)| e.clone());
                            if if_none == Some("*") && existing_etag.is_some() {
                                ("412 Precondition Failed", None, Vec::new())
                            } else if let Some(exp) = if_match {
                                if existing_etag.as_deref() != Some(exp) {
                                    ("412 Precondition Failed", None, Vec::new())
                                } else {
                                    let seq = guard.ver_counter.fetch_add(1, Ordering::SeqCst) + 1;
                                    let new_etag = format!("\"v{seq}\"");
                                    guard.objects.insert(key, (new_etag.clone(), body));
                                    ("200 OK", Some(new_etag), Vec::new())
                                }
                            } else {
                                let seq = guard.ver_counter.fetch_add(1, Ordering::SeqCst) + 1;
                                let new_etag = format!("\"v{seq}\"");
                                guard.objects.insert(key, (new_etag.clone(), body));
                                ("200 OK", Some(new_etag), Vec::new())
                            }
                        }
                        "DELETE" => {
                            st.lock().unwrap().objects.remove(&key);
                            ("204 No Content", None, Vec::new())
                        }
                        _ => ("405 Method Not Allowed", None, Vec::new()),
                    };

                let etag_line = etag_hdr
                    .map(|e| format!("ETag: {e}\r\n"))
                    .unwrap_or_default();
                let resp_len = if method == "HEAD" { 0 } else { resp_body.len() };
                let hdr = format!(
                    "HTTP/1.1 {status}\r\n{etag_line}Content-Length: {resp_len}\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(hdr.as_bytes()).await;
                if method != "HEAD" && !resp_body.is_empty() {
                    let _ = stream.write_all(&resp_body).await;
                }
            });
        }
    });

    format!("http://{addr}")
}
