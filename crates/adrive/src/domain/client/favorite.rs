//! V2 canonical Favorite API client calls using OAuth and instance-subdomain routing.
use super::*;
use crate::domain::endpoint::instance_business_endpoint;
use crate::domain::favorite::{ModifyFavoriteInput, SearchFavoritesInput, SearchFavoritesOutput};

impl Client {
    pub async fn add_favorite(
        &self,
        instance: &str,
        input: &ModifyFavoriteInput,
    ) -> Result<ResponseInfo> {
        input.validate()?;
        let client = self.favorite_client(instance, false)?;
        client
            .do_json_exact_no_content(Method::POST, "/v2/favorite/add", input)
            .await
    }

    pub async fn remove_favorite(
        &self,
        instance: &str,
        input: &ModifyFavoriteInput,
    ) -> Result<ResponseInfo> {
        input.validate()?;
        let client = self.favorite_client(instance, false)?;
        client
            .do_json_exact_no_content(Method::POST, "/v2/favorite/remove", input)
            .await
    }

    pub async fn search_favorites(
        &self,
        instance: &str,
        input: &SearchFavoritesInput,
    ) -> Result<SearchFavoritesOutput> {
        input.validate()?;
        let client = self.favorite_client(instance, true)?;
        let out: SearchFavoritesOutput = client
            .do_idempotent_json(Method::POST, "/v2/favorite/search", None, Some(input))
            .await?;
        out.validate_public_contract()?;
        Ok(out)
    }

    fn favorite_client(&self, instance: &str, allow_retries: bool) -> Result<Self> {
        if !self.uses_oauth() {
            return Err(Error::client(
                "favorite commands require --auth-mode oauth and a user with file:preview permission",
            ));
        }
        Ok(Self {
            inner: Arc::new(ClientInner {
                endpoint: instance_business_endpoint(&self.inner.endpoint, instance)?,
                oauth_instance_scope: Some(instance.to_string()),
                max_retry_count: if allow_retries {
                    self.inner.max_retry_count
                } else {
                    0
                },
                ..(*self.inner).clone()
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_mock_server(
        responses: Vec<String>,
    ) -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_clone = Arc::clone(&calls);
        let handle = tokio::spawn(async move {
            let mut captured = Vec::new();
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                calls_clone.fetch_add(1, Ordering::SeqCst);
                let mut buf = vec![0u8; 8192];
                let n = stream.read(&mut buf).await.unwrap();
                captured.push(String::from_utf8_lossy(&buf[..n]).to_string());
                stream.write_all(response.as_bytes()).await.unwrap();
                let _ = stream.shutdown().await;
            }
            captured
        });
        (format!("http://{addr}"), calls, handle)
    }

    fn oauth_client(endpoint: &str, max_retry_count: u32) -> (PathBuf, Client) {
        let (dir, manager) =
            super::super::tests::oauth_manager("http://127.0.0.1:8", "access-token-1", "refresh-1", "inst1");
        let client = Client::new_oauth(
            manager,
            Some(endpoint.to_string()),
            Some("cn-beijing".to_string()),
            ClientOptions {
                max_retry_count: Some(max_retry_count),
                ..Default::default()
            },
        )
        .unwrap();
        (dir, client)
    }

    #[tokio::test]
    async fn add_and_remove_send_canonical_post_and_require_exact_204() {
        let (endpoint, calls, handle) = spawn_mock_server(vec![
            "HTTP/1.1 204 No Content\r\nx-ids-request-id: req-add-1\r\nContent-Length: 0\r\n\r\n"
                .into(),
            "HTTP/1.1 204 No Content\r\nx-ids-request-id: req-rm-1\r\nContent-Length: 0\r\n\r\n"
                .into(),
        ])
        .await;
        let (dir, client) = oauth_client(&endpoint, 2);

        let add_info = client
            .add_favorite(
                "inst1",
                &ModifyFavoriteInput {
                    space_id: "space1".into(),
                    path: "docs/report.pdf".into(),
                },
            )
            .await
            .unwrap();
        assert_eq!(add_info.status_code, 204);
        assert_eq!(add_info.request_id, "req-add-1");

        let rm_info = client
            .remove_favorite(
                "inst1",
                &ModifyFavoriteInput {
                    space_id: "space1".into(),
                    path: "docs/".into(),
                },
            )
            .await
            .unwrap();
        assert_eq!(rm_info.status_code, 204);
        assert_eq!(rm_info.request_id, "req-rm-1");
        assert_eq!(calls.load(Ordering::SeqCst), 2);

        let captured = handle.await.unwrap();
        assert!(captured[0].starts_with("POST /v2/favorite/add HTTP/1.1"));
        assert!(captured[0].contains(r#"{"SpaceId":"space1","Path":"docs/report.pdf"}"#));
        assert!(captured[1].starts_with("POST /v2/favorite/remove HTTP/1.1"));
        assert!(captured[1].contains(r#"{"SpaceId":"space1","Path":"docs/"}"#));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn add_rejects_non_204_success_and_does_not_retry_503() {
        let err_body = r#"{"Error":{"Code":"ServiceUnavailable.FavoriteSearch","Message":"busy"}}"#;
        let (endpoint, calls, handle) = spawn_mock_server(vec![
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}".into(),
            format!(
                "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                err_body.len(),
                err_body
            ),
        ])
        .await;
        let (dir, client) = oauth_client(&endpoint, 2);
        let input = ModifyFavoriteInput {
            space_id: "space1".into(),
            path: "docs/a.txt".into(),
        };

        let err = client.add_favorite("inst1", &input).await.unwrap_err();
        assert!(matches!(err, Error::InvalidResponse(_)), "err={err:?}");

        let err = client.remove_favorite("inst1", &input).await.unwrap_err();
        assert!(matches!(err, Error::Server(_)), "err={err:?}");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        let _ = handle.await.unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn search_retries_transient_503_and_decodes_items() {
        let ok_body = r#"{"Items":[{"InstanceId":"inst1","SpaceId":"space1","Path":"docs/a.txt","Name":"a.txt","Type":"file","ContentType":"text/plain","UpdatedAt":"2026-12-08T12:00:00.000Z","Size":12,"ETag":"\"e1\"","Starred":true}],"NextMarker":"m2"}"#;
        let err_body = r#"{"Error":{"Code":"ServiceUnavailable.FavoriteSearch","Message":"busy"}}"#;
        let (endpoint, calls, handle) = spawn_mock_server(vec![
            format!(
                "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                err_body.len(),
                err_body
            ),
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nx-ids-request-id: req-s-1\r\nContent-Length: {}\r\n\r\n{}",
                ok_body.len(),
                ok_body
            ),
        ])
        .await;
        let (dir, client) = oauth_client(&endpoint, 2);
        let out = client
            .search_favorites(
                "inst1",
                &SearchFavoritesInput {
                    space_id: "space1".into(),
                    query: Some("a".into()),
                    limit: Some(10),
                    marker: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(out.response_info.request_id, "req-s-1");
        assert_eq!(out.items.len(), 1);
        assert_eq!(out.items[0].path, "docs/a.txt");
        assert_eq!(out.next_marker, "m2");
        let captured = handle.await.unwrap();
        assert!(captured[0].starts_with("POST /v2/favorite/search HTTP/1.1"));
        assert!(captured[0].contains(r#"{"SpaceId":"space1","Query":"a","Limit":10}"#));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn search_fails_closed_on_missing_required_response_fields() {
        let missing_next_marker = r#"{"Items":[]}"#;
        let (endpoint, _, handle) = spawn_mock_server(vec![format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nx-ids-request-id: req-bad-1\r\nContent-Length: {}\r\n\r\n{}",
            missing_next_marker.len(),
            missing_next_marker
        )])
        .await;
        let (dir, client) = oauth_client(&endpoint, 0);
        let err = client
            .search_favorites(
                "inst1",
                &SearchFavoritesInput {
                    space_id: "space1".into(),
                    query: None,
                    limit: None,
                    marker: None,
                },
            )
            .await
            .unwrap_err();
        assert!(!matches!(err, Error::Server(_)), "err={err:?}");
        let _ = handle.await.unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }
}
