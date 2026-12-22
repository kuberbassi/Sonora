//! YouTube / YouTube Music song comments reader and continuation parser.

use crate::crypto::sapisid_hash_header;
use crate::{YtmClient, YtmResult, parse_music_video_counterpart};
use serde_json::{Value, json};
use sonora_model::{CommentPage, CommentThread, SongComment};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

const YT_WEB_BASE_URL: &str = "https://www.youtube.com/youtubei/v1";
const YT_WEB_VERSION: &str = "2.20260401.00.00";

/// Extracts the `comment-item-section` continuation token (or turned-off state) from YouTube's `next` payload.
pub fn parse_comment_thread_section(
    root: &Value,
    video_id: &str,
    from_video: bool,
) -> CommentThread {
    let sec = find_first(root, &|obj| {
        obj.get("itemSectionRenderer")
            .and_then(|s| s.get("sectionIdentifier"))
            .and_then(Value::as_str)
            == Some("comment-item-section")
    })
    .and_then(|o| o.get("itemSectionRenderer"));

    let turned_off = sec.is_some_and(|s| {
        let mut texts = Vec::new();
        collect_texts(s, &mut texts);
        texts
            .iter()
            .any(|t| t.to_ascii_lowercase().contains("turned off"))
    });
    let first_token = if turned_off {
        None
    } else {
        sec.and_then(|s| {
            find_first(s, &|obj| obj.get("continuationCommand").is_some())
                .and_then(|o| o.pointer("/continuationCommand/token"))
                .and_then(Value::as_str)
                .map(ToString::to_string)
        })
    };
    CommentThread {
        video_id: video_id.to_string(),
        first_token: first_token.clone(),
        turned_off: turned_off || sec.is_none(),
        from_video,
    }
}

fn newest_comment_token<'a>(root: &'a Value, continuation_token: &str) -> Option<&'a str> {
    find_first(root, &|node| node.get("sortFilterSubMenuRenderer").is_some())
        .and_then(|node| node.pointer("/sortFilterSubMenuRenderer/subMenuItems"))
        .and_then(Value::as_array)
        .and_then(|items| items.iter().find(|item| {
            let title = item.get("title").and_then(Value::as_str).unwrap_or("");
            (title.eq_ignore_ascii_case("Newest") || title.eq_ignore_ascii_case("Newest first"))
                && item.get("selected").and_then(Value::as_bool) != Some(true)
        }))
        .and_then(|item| item.pointer("/serviceEndpoint/continuationCommand/token"))
        .and_then(Value::as_str)
        .filter(|token| *token != continuation_token)
}

/// Parses a `next` continuation response into ordered comments, next cursor token, and post params.
pub fn parse_comment_page(root: &Value) -> CommentPage {
    let entities = extract_entities(root);
    let keyed = extract_entity_comments(root);

    let items: Vec<&Value> = root
        .get("onResponseReceivedEndpoints")
        .and_then(Value::as_array)
        .map(|endpoints| {
            endpoints
                .iter()
                .filter_map(|ep| {
                    ep.get("reloadContinuationItemsCommand")
                        .or_else(|| ep.get("appendContinuationItemsAction"))
                })
                .filter(|cmd| {
                    cmd.get("slot").and_then(Value::as_str)
                        != Some("RELOAD_CONTINUATION_SLOT_HEADER")
                })
                .filter_map(|cmd| cmd.get("continuationItems").and_then(Value::as_array))
                .flatten()
                .collect()
        })
        .unwrap_or_default();

    let mut ordered = Vec::new();
    for item in &items {
        let Some(vm) = find_first(item, &|obj| {
            obj.get("commentKey").is_some_and(Value::is_string)
                && obj.get("toolbarStateKey").is_some_and(Value::is_string)
        }) else {
            continue;
        };
        let Some(comment_key) = vm.get("commentKey").and_then(Value::as_str) else {
            continue;
        };
        let Some(base) = keyed.get(comment_key).cloned() else {
            continue;
        };
        let replies_node = item.pointer("/commentThreadRenderer/replies");
        ordered.push(attach_toolbar_actions(base, vm, &entities, replies_node));
    }
    if ordered.is_empty() {
        ordered = comments_in_source_order(root, &keyed);
    }

    let next = items
        .last()
        .and_then(|last| last.get("continuationItemRenderer"))
        .and_then(|c| find_first(c, &|obj| obj.get("continuationCommand").is_some()))
        .and_then(|o| o.pointer("/continuationCommand/token"))
        .and_then(Value::as_str)
        .map(ToString::to_string);

    let create_params = find_first(root, &|obj| {
        obj.get("createCommentParams").is_some_and(Value::is_string)
    })
    .and_then(|o| o.get("createCommentParams"))
    .and_then(Value::as_str)
    .map(ToString::to_string);

    CommentPage {
        comments: ordered,
        next,
        create_params,
    }
}

fn comments_in_source_order(root: &Value, comments: &HashMap<String, SongComment>) -> Vec<SongComment> {
    let Some(mutations) = root.pointer("/frameworkUpdates/entityBatchUpdate/mutations").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen_keys = HashSet::new();
    let mut positions = HashMap::new();
    let mut ordered: Vec<SongComment> = Vec::new();
    for mutation in mutations {
        let Some(key) = mutation.get("entityKey").and_then(Value::as_str) else { continue };
        if !seen_keys.insert(key) { continue; }
        let Some(comment) = comments.get(key).cloned() else { continue };
        if let Some(&index) = positions.get(&comment.id) {
            ordered[index] = comment;
        } else {
            positions.insert(comment.id.clone(), ordered.len());
            ordered.push(comment);
        }
    }
    ordered
}

fn extract_entities(root: &Value) -> HashMap<String, Value> {
    let mut out = HashMap::new();
    let Some(mutations) = root
        .pointer("/frameworkUpdates/entityBatchUpdate/mutations")
        .and_then(Value::as_array)
    else {
        return out;
    };
    for m in mutations {
        let Some(key) = m.get("entityKey").and_then(Value::as_str) else {
            continue;
        };
        let Some(inner) = m
            .get("payload")
            .and_then(Value::as_object)
            .and_then(|p| p.values().next())
            .filter(|v| v.is_object())
        else {
            continue;
        };
        out.insert(key.to_string(), inner.clone());
    }
    out
}

fn extract_entity_comments(root: &Value) -> HashMap<String, SongComment> {
    let mut out = HashMap::new();
    let Some(mutations) = root
        .pointer("/frameworkUpdates/entityBatchUpdate/mutations")
        .and_then(Value::as_array)
    else {
        return out;
    };
    for m in mutations {
        let Some(key) = m.get("entityKey").and_then(Value::as_str) else {
            continue;
        };
        let Some(p) = m.pointer("/payload/commentEntityPayload") else {
            continue;
        };
        let Some(text) = p.pointer("/properties/content/content").and_then(Value::as_str) else {
            continue;
        };
        let Some(id) = p
            .pointer("/properties/commentId")
            .and_then(Value::as_str)
            .or_else(|| p.get("key").and_then(Value::as_str))
        else {
            continue;
        };
        let opt_count = |ptr: &str| {
            p.pointer(ptr)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "0")
                .map(ToString::to_string)
        };
        let reply_level = p
            .pointer("/properties/replyLevel")
            .and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
            })
            .unwrap_or(0);
        out.insert(
            key.to_string(),
            SongComment {
                id: id.to_string(),
                author: p
                    .pointer("/author/displayName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                avatar_url: p
                    .pointer("/author/avatarThumbnailUrl")
                    .and_then(Value::as_str)
                    .map(ToString::to_string),
                text: text.to_string(),
                published: p
                    .pointer("/properties/publishedTime")
                    .and_then(Value::as_str)
                    .map(ToString::to_string),
                likes: opt_count("/toolbar/likeCountNotliked"),
                likes_with_mine: opt_count("/toolbar/likeCountLiked"),
                replies: opt_count("/toolbar/replyCount"),
                by_creator: p.pointer("/author/isCreator").and_then(Value::as_bool) == Some(true)
                    || p.pointer("/author/isCreator").and_then(Value::as_str) == Some("true"),
                mine: p.pointer("/author/isCurrentUser").and_then(Value::as_bool) == Some(true)
                    || p.pointer("/author/isCurrentUser").and_then(Value::as_str) == Some("true"),
                liked: false,
                like_action: None,
                unlike_action: None,
                reply_params: None,
                delete_action: None,
                replies_token: None,
                is_reply: reply_level > 0,
            },
        );
    }
    out
}

fn attach_toolbar_actions(
    mut c: SongComment,
    vm: &Value,
    entities: &HashMap<String, Value>,
    replies_node: Option<&Value>,
) -> SongComment {
    let surface = vm
        .get("toolbarSurfaceKey")
        .and_then(Value::as_str)
        .and_then(|k| entities.get(k));
    let state = vm
        .get("toolbarStateKey")
        .and_then(Value::as_str)
        .and_then(|k| entities.get(k));

    let endpoint_str = |root: Option<&Value>, name: &str, field: &str| -> Option<String> {
        let r = root?;
        find_first(r, &|obj| obj.get(name).is_some())
            .and_then(|o| o.pointer(&format!("/{name}/{field}")))
            .and_then(Value::as_str)
            .map(ToString::to_string)
    };
    let comment_action = |cmd: &str| {
        endpoint_str(
            surface.and_then(|s| s.get(cmd)),
            "performCommentActionEndpoint",
            "action",
        )
    };
    let delete_menu = surface.and_then(|s| s.get("menuCommand")).and_then(|menu| {
        find_first(menu, &|obj| {
            obj.get("icon")
                .and_then(|v| v.get("iconType"))
                .and_then(Value::as_str)
                == Some("DELETE")
        })
    });

    c.liked = state
        .and_then(|st| st.get("likeState"))
        .and_then(Value::as_str)
        == Some("TOOLBAR_LIKE_STATE_LIKED");
    c.like_action = comment_action("likeCommand");
    c.unlike_action = comment_action("unlikeCommand");
    c.reply_params = endpoint_str(
        surface.and_then(|s| s.get("replyCommand")),
        "createCommentReplyEndpoint",
        "createReplyParams",
    );
    c.delete_action = endpoint_str(delete_menu, "performCommentActionEndpoint", "action");
    c.replies_token = if c.replies.is_some() {
        endpoint_str(replies_node, "continuationCommand", "token")
    } else {
        None
    };
    c
}

impl YtmClient {
    async fn post_youtube_web(&self, endpoint: &str, payload: Value, cookie: Option<&str>) -> YtmResult<Value> {
        let mut req = self
            .http
            .post(format!("{YT_WEB_BASE_URL}/{endpoint}?prettyPrint=false"))
            .timeout(Duration::from_secs(10))
            .header("User-Agent", crate::USER_AGENT)
            .header("X-YouTube-Client-Name", "1")
            .header("X-YouTube-Client-Version", YT_WEB_VERSION)
            .header("Origin", "https://www.youtube.com")
            .header("Referer", "https://www.youtube.com/")
            .header("Content-Type", "application/json")
            .json(&payload);
        if let Some(c) = cookie.filter(|s| !s.trim().is_empty()) {
            req = req.header("Cookie", c);
            if let Some(auth) = sapisid_hash_header(c, "https://www.youtube.com") {
                req = req.header("Authorization", auth).header("X-Goog-AuthUser", "0");
            }
        }
        let resp = req.send().await?.error_for_status()?;
        Ok(resp.json::<Value>().await?)
    }

    pub async fn open_comment_thread(
        &self,
        video_id: &str,
        cookie: Option<&str>,
    ) -> YtmResult<CommentThread> {
        let web_ctx = json!({
            "client": {
                "clientName": "WEB",
                "clientVersion": YT_WEB_VERSION,
                "hl": "en",
                "gl": self.get_country_code(),
            }
        });
        let own_raw = self
            .post_youtube_web("next", json!({ "context": web_ctx, "videoId": video_id }), cookie)
            .await?;
        let own = parse_comment_thread_section(&own_raw, video_id, false);
        if own.first_token.is_some() {
            return Ok(own);
        }

        // Fall back to official music video counterpart when Topic track comments are turned off.
        let ytm_raw = self
            .post_ytm(
                crate::YTM_NEXT_URL,
                json!({
                    "context": self.scoped_context_opt(cookie).await,
                    "videoId": video_id,
                    "isAudioOnly": false,
                }),
                cookie,
            )
            .await;
        if let Ok(raw) = ytm_raw {
            if let Some(other) = parse_music_video_counterpart(&raw, video_id) {
                if other != video_id {
                    if let Ok(vid_raw) = self
                        .post_youtube_web(
                            "next",
                            json!({
                                "context": {
                                    "client": {
                                        "clientName": "WEB",
                                        "clientVersion": YT_WEB_VERSION,
                                        "hl": "en",
                                        "gl": self.get_country_code(),
                                    }
                                },
                                "videoId": other
                            }),
                            cookie,
                        )
                        .await
                    {
                        let thread = parse_comment_thread_section(&vid_raw, &other, true);
                        if thread.first_token.is_some() {
                            return Ok(thread);
                        }
                    }
                }
            }
        }
        Ok(own)
    }

    pub async fn fetch_comment_page(
        &self,
        continuation_token: &str,
        cookie: Option<&str>,
    ) -> YtmResult<CommentPage> {
        let payload = json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": YT_WEB_VERSION,
                    "hl": "en",
                    "gl": self.get_country_code(),
                }
            },
            "continuation": continuation_token,
        });
        let mut raw = self.post_youtube_web("next", payload.clone(), cookie).await?;
        // The initial response can include a provider sort menu. Its continuation
        // selects chronological order for the whole thread, including later pages.
        let newest_token = newest_comment_token(&raw, continuation_token).map(str::to_owned);
        if let Some(token) = newest_token {
            let mut sorted_payload = payload;
            sorted_payload["continuation"] = json!(token);
            if let Ok(sorted) = self.post_youtube_web("next", sorted_payload, cookie).await {
                raw = sorted;
            }
        }
        Ok(parse_comment_page(&raw))
    }

    /// Mutations use the exact parameters returned by the signed-in YouTube comment UI.
    /// A post is never automatically retried, so a lost reply cannot create duplicates.
    pub async fn mutate_comment(&self, kind: &str, params: &str, text: Option<&str>, cookie: &str) -> YtmResult<CommentPage> {
        if params.trim().is_empty() || cookie.trim().is_empty() {
            return Err(crate::YtmError::Parse("Sign in to YouTube before changing comments".into()));
        }
        let mut payload = json!({ "context": { "client": { "clientName": "WEB", "clientVersion": YT_WEB_VERSION, "hl": "en", "gl": self.get_country_code() } } });
        let endpoint = match kind {
            "post" | "reply" => {
                let text = text.unwrap_or("").trim();
                if text.is_empty() || text.chars().count() > 10_000 { return Err(crate::YtmError::Parse("Enter a comment between 1 and 10000 characters".into())); }
                payload["commentText"] = json!(text);
                if kind == "post" { payload["createCommentParams"] = json!(params); "comment/create_comment" }
                else { payload["createReplyParams"] = json!(params); "comment/create_comment_reply" }
            }
            "action" => { payload["actions"] = json!([params]); "comment/perform_comment_action" }
            _ => return Err(crate::YtmError::Parse("Unsupported comment action".into())),
        };
        let raw = self.post_youtube_web(endpoint, payload, Some(cookie)).await?;
        let results = raw.get("actionResult").into_iter().chain(raw.get("actionResults").and_then(Value::as_array).into_iter().flatten());
        for result in results {
            if result.get("status").and_then(Value::as_str).is_some_and(|status| status != "STATUS_SUCCEEDED") {
                return Err(crate::YtmError::Parse(result.pointer("/feedback/0/text").and_then(Value::as_str).unwrap_or("YouTube did not accept the comment action").to_string()));
            }
        }
        Ok(parse_comment_page(&raw))
    }

}

fn find_first<'a, F>(node: &'a Value, pred: &F) -> Option<&'a Value>
where
    F: Fn(&serde_json::Map<String, Value>) -> bool,
{
    match node {
        Value::Object(map) => {
            if pred(map) {
                return Some(node);
            }
            map.values().find_map(|v| find_first(v, pred))
        }
        Value::Array(arr) => arr.iter().find_map(|v| find_first(v, pred)),
        _ => None,
    }
}

fn collect_texts(node: &Value, out: &mut Vec<String>) {
    match node {
        Value::Object(map) => {
            if let Some(txt) = map.get("text").and_then(Value::as_str) {
                out.push(txt.to_string());
            }
            for v in map.values() {
                collect_texts(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_texts(v, out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_without_view_models_keep_mutation_order() {
        let mutations: Vec<Value> = (0..16).map(|index| json!({
            "entityKey": format!("key-{index}"),
            "payload": {"commentEntityPayload": {
                "properties": {"commentId": format!("id-{index}"), "content": {"content": format!("Text {index}")}},
                "author": {"displayName": "Listener"}
            }}
        })).collect();
        let root = json!({"frameworkUpdates":{"entityBatchUpdate":{"mutations":mutations}}});
        let page = parse_comment_page(&root);
        let ids: Vec<_> = page.comments.iter().map(|comment| comment.id.as_str()).collect();
        let expected: Vec<_> = (0..16).map(|index| format!("id-{index}")).collect();
        assert_eq!(ids, expected.iter().map(String::as_str).collect::<Vec<_>>());
    }

    #[test]
    fn fallback_comments_keep_first_position_and_latest_value_for_duplicate_ids() {
        let mutation = |key: &str, id: &str, text: &str| json!({
            "entityKey": key,
            "payload": {"commentEntityPayload": {"properties": {"commentId": id, "content": {"content": text}}}}
        });
        let root = json!({"frameworkUpdates":{"entityBatchUpdate":{"mutations":[
            mutation("a", "one", "old"), mutation("b", "two", "middle"), mutation("c", "one", "new")
        ]}}});
        let page = parse_comment_page(&root);
        assert_eq!(page.comments.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["one", "two"]);
        assert_eq!(page.comments[0].text, "new");
    }

    #[test]
    fn parses_android_comment_fixtures_with_actions_and_replies() {
        let load = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        let initial = load(include_str!("../../../core/src/test/resources/comments/page.json"));
        let newest = newest_comment_token(&initial, "initial").expect("newest sort option");
        assert!(!newest.is_empty());
        assert!(newest_comment_token(&initial, newest).is_none());
        let page = parse_comment_page(&initial);
        assert_eq!(page.comments.len(), 5);
        assert_eq!(page.comments[0].author, "@jhaber..2026");
        assert_eq!(page.comments[0].likes.as_deref(), Some("429K"));
        assert_eq!(page.comments[0].replies.as_deref(), Some("976"));
        assert!(page.next.is_some());

        let threads = parse_comment_page(&load(include_str!("../../../core/src/test/resources/comments/threads.json")));
        assert_eq!(threads.comments.len(), 2);
        assert!(threads.comments[0].replies_token.is_some());

        let replies = parse_comment_page(&load(include_str!("../../../core/src/test/resources/comments/replies.json")));
        assert_eq!(replies.comments.len(), 2);
        assert!(replies.comments.iter().all(|c| c.is_reply && c.replies_token.is_none()));
        assert!(replies.next.is_some());

        let signed_in = parse_comment_page(&load(include_str!("../../../core/src/test/resources/comments/threads-signed-in.json")));
        assert_eq!(signed_in.comments.len(), 2);
        let mine = &signed_in.comments[0];
        assert!(mine.liked);
        assert_eq!(mine.like_action.as_deref(), Some("LIKE-ACTION"));
        assert_eq!(mine.unlike_action.as_deref(), Some("UNLIKE-ACTION"));
        assert_eq!(mine.reply_params.as_deref(), Some("REPLY-PARAMS"));
        assert_eq!(mine.delete_action.as_deref(), Some("DELETE-ACTION"));
        assert!(signed_in.comments[1].delete_action.is_none());
    }

    #[test]
    fn parses_comment_thread_and_entity_page() {
        let next_fixture = json!({
            "contents": {
                "itemSectionRenderer": {
                    "sectionIdentifier": "comment-item-section",
                    "contents": [{
                        "continuationItemRenderer": {
                            "continuationEndpoint": {
                                "continuationCommand": { "token": "COMMENT_CURSOR_1" }
                            }
                        }
                    }]
                }
            }
        });
        let thread = parse_comment_thread_section(&next_fixture, "vid1", false);
        assert_eq!(thread.first_token.as_deref(), Some("COMMENT_CURSOR_1"));
        assert!(!thread.turned_off);

        let page_fixture = json!({
            "onResponseReceivedEndpoints": [{
                "reloadContinuationItemsCommand": {
                    "slot": "RELOAD_CONTINUATION_SLOT_BODY",
                    "continuationItems": [
                        {
                            "commentThreadRenderer": {
                                "commentViewModel": {
                                    "commentViewModel": {
                                        "commentKey": "ck_1",
                                        "toolbarStateKey": "ts_1"
                                    }
                                }
                            }
                        },
                        {
                            "continuationItemRenderer": {
                                "continuationCommand": { "token": "COMMENT_CURSOR_2" }
                            }
                        }
                    ]
                }
            }],
            "frameworkUpdates": {
                "entityBatchUpdate": {
                    "mutations": [
                        {
                            "entityKey": "ck_1",
                            "payload": {
                                "commentEntityPayload": {
                                    "properties": {
                                        "commentId": "c1",
                                        "content": { "content": "Clean mix!" },
                                        "publishedTime": "2 days ago"
                                    },
                                    "author": {
                                        "displayName": "Listener",
                                        "isCreator": false
                                    },
                                    "toolbar": {
                                        "likeCountNotliked": "42",
                                        "replyCount": "3"
                                    }
                                }
                            }
                        },
                        {
                            "entityKey": "ts_1",
                            "payload": {
                                "engagementToolbarStateEntityPayload": {
                                    "likeState": "TOOLBAR_LIKE_STATE_INDIFFERENT"
                                }
                            }
                        }
                    ]
                }
            }
        });
        let page = parse_comment_page(&page_fixture);
        assert_eq!(page.comments.len(), 1);
        assert_eq!(page.comments[0].text, "Clean mix!");
        assert_eq!(page.comments[0].likes.as_deref(), Some("42"));
        assert_eq!(page.next.as_deref(), Some("COMMENT_CURSOR_2"));
    }
}
