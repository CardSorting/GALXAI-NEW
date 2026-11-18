// [LAYER: UI]
//! End-to-end integration tests for Commission 20 Marketplace Community features:
//! like/dislike reactions, favorites, star ratings, threaded comments, helpful toggles,
//! top_rated/most_liked sorting, and cross-tenant isolation.

use axum::http::{Method, StatusCode};
use serde_json::json;

use galxai::api::build_router;
use galxai::build_production_fabric;

use crate::c17_harness::{send_json, TempDirCleanup};

#[tokio::test]
async fn c20_marketplace_community_reactions_favorites_reviews_and_isolation() {
    let tmp = std::env::temp_dir().join(format!("galxai-c20-comm-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let _cleanup = TempDirCleanup(tmp.clone());

    let fabric = build_production_fabric("c20-comm-secret", Some(&tmp), true).unwrap();
    fabric.ledger.register_tenant_token("ten_ca", "tok_ca");
    fabric.ledger.register_tenant_token("ten_cb", "tok_cb");
    let app = build_router(fabric.clone());

    // Unauthenticated favorites & community mutations are rejected with 401
    let (st_unauth_fav, _) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes/favorites",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_unauth_fav, StatusCode::UNAUTHORIZED);

    let (st_unauth_vote, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/scriptum-resume/reaction",
        None,
        None,
        None,
        Some(json!({ "vote": "like" })),
    )
    .await;
    assert_eq!(st_unauth_vote, StatusCode::UNAUTHORIZED);

    // Reactions & Favorites across tenants
    let (st_like, like_val) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/scriptum-resume/reaction",
        Some("tok_ca"),
        None,
        None,
        Some(json!({ "vote": "like" })),
    )
    .await;
    assert_eq!(st_like, StatusCode::OK);
    assert_eq!(like_val["summary"]["likes"], 1);
    assert_eq!(like_val["summary"]["viewer_vote"], "like");

    let (_, dislike_val) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/scriptum-resume/reaction",
        Some("tok_cb"),
        None,
        None,
        Some(json!({ "vote": "dislike" })),
    )
    .await;
    assert_eq!(dislike_val["summary"]["likes"], 1);
    assert_eq!(dislike_val["summary"]["dislikes"], 1);

    // Bookmark favorites & favorites_only filtering
    let (st_fav, fav_val) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/scriptum-resume/favorite",
        Some("tok_ca"),
        None,
        None,
        Some(json!({ "favorited": true })),
    )
    .await;
    assert_eq!(st_fav, StatusCode::OK);
    assert_eq!(fav_val["summary"]["favorites_count"], 1);

    let (st_favs, favs_list) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes/favorites",
        Some("tok_ca"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_favs, StatusCode::OK);
    assert_eq!(favs_list["favorite_theme_ids"], json!(["scriptum-resume"]));

    let (st_only, only_val) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes?favorites_only=true",
        Some("tok_ca"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_only, StatusCode::OK);
    assert_eq!(only_val["themes"].as_array().unwrap().len(), 1);
    assert_eq!(only_val["themes"][0]["theme_id"], "scriptum-resume");

    // Star ratings, threaded replies, helpful toggle, and author-only deletion
    let (st_bad_rate, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/scriptum-resume/comments",
        Some("tok_ca"),
        None,
        None,
        Some(json!({ "rating": 7, "body": "Out of bounds" })),
    )
    .await;
    assert_eq!(st_bad_rate, StatusCode::BAD_REQUEST);

    let (st_rev, rev_val) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/scriptum-resume/comments",
        Some("tok_ca"),
        None,
        None,
        Some(json!({
            "rating": 5,
            "headline": "Sharp archival layout",
            "body": "Great typography for executive dossiers and speaking notes."
        })),
    )
    .await;
    assert_eq!(st_rev, StatusCode::CREATED);
    let comment_id = rev_val["review"]["comment_id"]
        .as_str()
        .unwrap()
        .to_string();

    let (st_reply, reply_val) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/scriptum-resume/comments",
        Some("tok_cb"),
        None,
        None,
        Some(json!({
            "body": "Does it keep existing copy on theme switch?",
            "parent_comment_id": comment_id
        })),
    )
    .await;
    assert_eq!(st_reply, StatusCode::CREATED);
    assert_eq!(reply_val["review"]["parent_comment_id"], comment_id);

    // Top-rated sort brings reviewed 5-star theme to index 0
    let (st_top, top_val) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes?sort=top_rated&per_page=4",
        Some("tok_ca"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_top, StatusCode::OK);
    assert_eq!(top_val["themes"][0]["theme_id"], "scriptum-resume");

    let (st_help, help_val) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/themes/scriptum-resume/comments/{comment_id}/helpful"),
        Some("tok_cb"),
        None,
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(st_help, StatusCode::OK);
    assert_eq!(help_val["review"]["helpful_count"], 1);

    let (st_comm, comm_val) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes/scriptum-resume/community",
        Some("tok_ca"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_comm, StatusCode::OK);
    assert_eq!(comm_val["summary"]["avg_rating_milli"], 5000);
    assert_eq!(comm_val["summary"]["comment_count"], 2);
    assert!(!comm_val["similar_theme_ids"].as_array().unwrap().is_empty());

    // Non-author Tenant B cannot delete Tenant A's comment (403); Author Tenant A can (200)
    let (st_forbid, _) = send_json(
        &app,
        Method::DELETE,
        &format!("/v1/cms/themes/scriptum-resume/comments/{comment_id}"),
        Some("tok_cb"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_forbid, StatusCode::FORBIDDEN);

    let (st_del, _) = send_json(
        &app,
        Method::DELETE,
        &format!("/v1/cms/themes/scriptum-resume/comments/{comment_id}"),
        Some("tok_ca"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_del, StatusCode::OK);

    let (_, after_del) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes/scriptum-resume/community",
        Some("tok_ca"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(after_del["summary"]["comment_count"], 0);

    // Cross-tenant custom theme community isolation: Tenant B gets 404 for Tenant A's private theme
    let mut private_manifest = serde_json::to_value(
        fabric
            .cms_themes
            .get_theme(Some("ten_ca"), "atelier-folio", None)
            .unwrap(),
    )
    .unwrap();
    private_manifest["theme_id"] = json!("ca-private-theme");
    private_manifest["name"] = json!("CA Private Theme");
    private_manifest["is_builtin"] = json!(false);
    let (st_reg, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes",
        Some("tok_ca"),
        None,
        None,
        Some(private_manifest),
    )
    .await;
    assert_eq!(st_reg, StatusCode::CREATED);

    let (st_iso, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/ca-private-theme/reaction",
        Some("tok_cb"),
        None,
        None,
        Some(json!({ "vote": "like" })),
    )
    .await;
    assert_eq!(st_iso, StatusCode::NOT_FOUND);
}
