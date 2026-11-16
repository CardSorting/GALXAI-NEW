// [LAYER: UI]
//! Multi-replica Cloudflare-native coordination tests proving zero-Redis horizontal
//! coherence in production via:
//! 1. `CmsCoordinationDO` SQLite HTTP bridge (`/internal/coordination/:namespace/*`).
//! 2. Bare Cloudflare R2 S3 conditional writes (`If-None-Match: *`, `If-Match: <etag>`)
//!    returning `412 Precondition Failed` on CAS mismatch + R2 exclusive leases.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use galxai::domain::types::{
    CmsPageOverlay, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest, CreateOrderRequest,
    CreateProductRequest, FabricError, LoginPortalRequest, OrderLineInput, PublishCmsRequest,
    RegisterPortalUserRequest,
};
use galxai::infrastructure::cf_coordination::CloudflareCoordinationClient;
use galxai::{build_production_fabric_with_cloudflare, CloudflareBackendConfig};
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

async fn spawn_mock_coordination_do(expected_secret: &'static str) -> String {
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

async fn spawn_mock_conditional_r2() -> String {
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
                                (
                                    &format!("200 OK"),
                                    Some(etag.clone()),
                                    vec![data.len() as u8],
                                )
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

fn sample_page(title: &str) -> CmsPageOverlay {
    CmsPageOverlay {
        slug: "home".to_string(),
        title: title.to_string(),
        badge: "Home".to_string(),
        summary: "Cloudflare native distributed site".to_string(),
        body: vec!["Zero-Redis production coordination".to_string()],
        sections: vec![],
        nav_placement: None,
        nav_group: None,
        translations: std::collections::BTreeMap::new(),
        version: 1,
        sha256_hash: String::new(),
        updated_at: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_cloudflare_do_multi_replica_cms_and_ops_coherence_without_redis() {
    let do_base = spawn_mock_coordination_do("cf_internal_secret_xyz").await;

    let cf_cfg = CloudflareBackendConfig {
        account_id: "acct_cf_prod".to_string(),
        api_token: "tok_cf_prod".to_string(),
        coordination_url: Some(do_base.clone()),
        internal_secret: Some("cf_internal_secret_xyz".to_string()),
        ..Default::default()
    };

    // Build two diskless replicas configured purely with Cloudflare DO coordination (zero Redis)
    let rep_a =
        build_production_fabric_with_cloudflare("cf-prod-master-secret", None, true, &cf_cfg)
            .unwrap();
    let rep_b =
        build_production_fabric_with_cloudflare("cf-prod-master-secret", None, true, &cf_cfg)
            .unwrap();

    assert!(rep_a.cms_ops.start_coherence_subscriber());
    assert!(rep_b.cms_ops.start_coherence_subscriber());
    assert!(rep_a.cms_bridge.start_coherence_subscriber());
    assert!(rep_b.cms_bridge.start_coherence_subscriber());

    // Direct DO CAS conflict check + unauthorized secret rejection
    let do_bad = CloudflareCoordinationClient::new(&do_base, "cms_ops", "wrong_secret");
    assert!(do_bad.get_ver("k").await.is_err());
    let do_ok =
        CloudflareCoordinationClient::new(&do_base, "direct_test", "cf_internal_secret_xyz");
    assert_eq!(
        do_ok
            .cas_state("k1", Some(0), Some(1), b"one")
            .await
            .unwrap(),
        Some(1)
    );
    assert_eq!(
        do_ok
            .cas_state("k1", Some(0), Some(2), b"stale")
            .await
            .unwrap(),
        None,
        "stale expected_ver=0 must fail CAS on CmsCoordinationDO"
    );

    // Replica A creates and publishes CMS site under slug "cf-do-store"
    let app = rep_a
        .cms_bridge
        .create_app(
            "tenant_cf",
            CreateCmsAppRequest {
                app_id: Some("app_cf_do_1".to_string()),
                name: "CF Native Commerce".to_string(),
                description: "Durable Object coordinated store".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![sample_page("CF Native Commerce")],
            },
        )
        .unwrap();
    rep_a
        .cms_bridge
        .publish_to_press(
            "tenant_cf",
            &app.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "cf-do-store".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();

    // Replica B resolves slug immediately & sees app in list_apps without Redis or shared disk
    assert_eq!(rep_b.cms_bridge.list_apps("tenant_cf").len(), 1);
    let resolved_b = rep_b
        .cms_bridge
        .get_published_by_slug("cf-do-store", None)
        .unwrap();
    assert_eq!(resolved_b.app_id, "app_cf_do_1");

    // Another tenant on Replica B cannot hijack slug "cf-do-store"
    let other_app = rep_b
        .cms_bridge
        .create_app(
            "tenant_rogue",
            CreateCmsAppRequest {
                app_id: Some("app_cf_rogue".to_string()),
                name: "Rogue Store".to_string(),
                description: "Attempt collision".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![sample_page("Rogue")],
            },
        )
        .unwrap();
    assert!(matches!(
        rep_b.cms_bridge.publish_to_press(
            "tenant_rogue",
            &other_app.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "cf-do-store".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        ),
        Err(FabricError::BadRequest(_))
    ));

    // Replica A creates staff owner + product; Replica B registers customer, signs in, & orders
    let owner_a = rep_a
        .cms_ops
        .owner_sso_login("cf-do-store", "app_cf_do_1", "tenant_cf", "Owner CF")
        .unwrap();
    let prod = rep_a
        .cms_ops
        .create_product(
            "cf-do-store",
            &owner_a.token,
            CreateProductRequest {
                sku: "CF-DO-01".to_string(),
                title: "Workers KV Token".to_string(),
                category: Some("Edge".to_string()),
                price_cents: 4500,
                currency: Some("USD".to_string()),
                initial_stock: Some(8),
                supplier_id: None,
                ..Default::default()
            },
        )
        .unwrap();

    let reg_b = rep_b
        .cms_ops
        .register_user(
            "cf-do-store",
            "app_cf_do_1",
            RegisterPortalUserRequest {
                email: "cf.buyer@example.com".to_string(),
                display_name: "CF Buyer".to_string(),
                password: "CloudflarePass#2026".to_string(),
                role: None,
                team: None,
            },
            None,
            false,
        )
        .unwrap();
    let login_b = rep_b
        .cms_ops
        .login_user(
            "cf-do-store",
            "app_cf_do_1",
            LoginPortalRequest {
                email: "cf.buyer@example.com".to_string(),
                password: "CloudflarePass#2026".to_string(),
                required_portal: None,
            },
        )
        .unwrap();
    assert_eq!(login_b.user.user_id, reg_b.user.user_id);

    let ord = rep_b
        .cms_ops
        .create_order(
            "cf-do-store",
            "app_cf_do_1",
            &login_b.token,
            CreateOrderRequest {
                customer_id: None,
                warehouse_id: None,
                items: vec![OrderLineInput {
                    product_id: prod.product_id,
                    quantity: 3,
                    ..Default::default()
                }],
                discount_cents: Some(0),
                tax_bps: Some(0),
                payment_method: None,
                ..Default::default()
            },
        )
        .unwrap();

    let snap_a = rep_a
        .cms_ops
        .get_workspace_snapshot("cf-do-store", "app_cf_do_1", &owner_a.token)
        .unwrap();
    assert!(snap_a.orders.iter().any(|o| o.order_id == ord.order_id));

    // Replica A records analytics visit + owner online presence -> Replica B sees both via CmsCoordinationDO
    rep_a
        .cms_bridge
        .record_site_visit("cf-do-store", "home", "fp_cf_1", None, Some("qr"))
        .unwrap();
    rep_a
        .cms_bridge
        .set_owner_chat_presence("tenant_cf", "app_cf_do_1", true)
        .unwrap();
    let analytics_b = rep_b
        .cms_bridge
        .get_site_analytics_by_slug("cf-do-store", None)
        .unwrap();
    assert_eq!(analytics_b.total_visits, 1);
    assert!(rep_b
        .cms_bridge
        .get_owner_chat_presence("cf-do-store")
        .unwrap());

    // Replica A deletes site -> Replica B immediately stops resolving slug and lists 0 apps
    rep_a
        .cms_bridge
        .delete_app("tenant_cf", "app_cf_do_1")
        .unwrap();
    assert!(rep_b.cms_bridge.list_apps("tenant_cf").is_empty());
    assert!(matches!(
        rep_b.cms_bridge.get_published_by_slug("cf-do-store", None),
        Err(FabricError::ArtifactNotFound(_))
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_cloudflare_r2_conditional_cas_and_leases_without_redis_or_do() {
    let r2_endpoint = spawn_mock_conditional_r2().await;

    let cf_cfg = CloudflareBackendConfig {
        account_id: "acct_cf_r2only".to_string(),
        api_token: "tok_r2only".to_string(),
        r2_bucket: Some("galxai-r2".to_string()),
        r2_endpoint: Some(r2_endpoint),
        r2_access_key_id: Some("r2_ak".to_string()),
        r2_secret_access_key: Some("r2_sk".to_string()),
        ..Default::default()
    };

    // Bare Cloudflare R2 replicas (no coordination_url, no Redis, no shared disk)
    let rep_a =
        build_production_fabric_with_cloudflare("r2-only-master-secret", None, true, &cf_cfg)
            .unwrap();
    let rep_b =
        build_production_fabric_with_cloudflare("r2-only-master-secret", None, true, &cf_cfg)
            .unwrap();

    // 1. Direct S3 If-None-Match: * and If-Match: <etag> HTTP 412 CAS checks
    let etag1 = rep_a
        .r2
        .put_bytes_cas("cas/r2_probe.json", br#"{"step":1}"#.to_vec(), None)
        .unwrap()
        .expect("R2 mock returns ETag");
    assert!(matches!(
        rep_b
            .r2
            .put_bytes_cas("cas/r2_probe.json", br#"{"step":9}"#.to_vec(), None)
            .unwrap_err(),
        FabricError::Conflict(_)
    ));
    let _etag2 = rep_a
        .r2
        .put_bytes_cas("cas/r2_probe.json", br#"{"step":2}"#.to_vec(), Some(&etag1))
        .unwrap();
    assert!(matches!(
        rep_b
            .r2
            .put_bytes_cas("cas/r2_probe.json", br#"{"step":3}"#.to_vec(), Some(&etag1))
            .unwrap_err(),
        FabricError::Conflict(_)
    ));

    // 2. Exclusive Cloudflare R2 conditional lease lock across replicas
    assert!(rep_a
        .r2
        .acquire_cf_lease("locks/r2_site.json", "owner_a", 10_000)
        .unwrap());
    assert!(!rep_b
        .r2
        .acquire_cf_lease("locks/r2_site.json", "owner_b", 10_000)
        .unwrap());
    rep_a.r2.release_cf_lease("locks/r2_site.json", "owner_a");
    assert!(rep_b
        .r2
        .acquire_cf_lease("locks/r2_site.json", "owner_b", 10_000)
        .unwrap());
    rep_b.r2.release_cf_lease("locks/r2_site.json", "owner_b");

    // 3. Cross-replica CmsOpsStore & Heav3nsPressBridge over R2 ETag coherence alone
    let app = rep_a
        .cms_bridge
        .create_app(
            "tenant_r2",
            CreateCmsAppRequest {
                app_id: Some("app_r2_1".to_string()),
                name: "R2 Coherent Store".to_string(),
                description: "R2 ETag conditional CAS store".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![sample_page("R2 Coherent Store")],
            },
        )
        .unwrap();
    rep_a
        .cms_bridge
        .publish_to_press(
            "tenant_r2",
            &app.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "r2-only-store".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();

    let resolved_b = rep_b
        .cms_bridge
        .get_published_by_slug("r2-only-store", None)
        .unwrap();
    assert_eq!(resolved_b.app_id, "app_r2_1");

    let owner_a = rep_a
        .cms_ops
        .owner_sso_login("r2-only-store", "app_r2_1", "tenant_r2", "R2 Owner")
        .unwrap();
    let reg_b = rep_b
        .cms_ops
        .register_user(
            "r2-only-store",
            "app_r2_1",
            RegisterPortalUserRequest {
                email: "r2.buyer@example.com".to_string(),
                display_name: "R2 Buyer".to_string(),
                password: "R2Conditional#2026".to_string(),
                role: None,
                team: None,
            },
            None,
            false,
        )
        .unwrap();
    let snap_a = rep_a
        .cms_ops
        .get_workspace_snapshot("r2-only-store", "app_r2_1", &owner_a.token)
        .unwrap();
    assert!(snap_a.users.iter().any(|u| u.user_id == reg_b.user.user_id));

    // Delete on Replica A propagates through R2 DELETE + HEAD 404 eviction to Replica B
    rep_a
        .cms_bridge
        .delete_app("tenant_r2", "app_r2_1")
        .unwrap();
    assert!(matches!(
        rep_b
            .cms_bridge
            .get_published_by_slug("r2-only-store", None),
        Err(FabricError::ArtifactNotFound(_))
    ));
}
