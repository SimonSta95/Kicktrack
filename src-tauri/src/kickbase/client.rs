use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use reqwest::{header, StatusCode};
use serde_json::Value;

use super::{
    dto::{KickbaseLoginRequest, KickbaseLoginResponse},
    error::CommandError,
};

const KICKBASE_BASE_URL: &str = "https://api.kickbase.com";

#[derive(Clone)]
pub struct KickbaseClient {
    http: reqwest::Client,
    base_url: Arc<str>,
    /// Last token Kickbase refused. Local expiry checks cannot see a revocation.
    rejected_token: Arc<Mutex<Option<String>>>,
}

impl KickbaseClient {
    pub fn new() -> Result<Self, reqwest::Error> {
        let mut default_headers = header::HeaderMap::new();
        default_headers.insert(
            header::ACCEPT_LANGUAGE,
            header::HeaderValue::from_static("de-DE,de;q=0.9,en;q=0.5"),
        );

        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("KickTrack/", env!("CARGO_PKG_VERSION")))
            .default_headers(default_headers)
            .build()?;

        Ok(Self {
            http,
            base_url: KICKBASE_BASE_URL.into(),
            rejected_token: Arc::default(),
        })
    }

    pub fn is_rejected(&self, token: &str) -> bool {
        self.rejected_token
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_deref()
            == Some(token)
    }

    pub(crate) fn reject_token(&self, token: &str) {
        *self
            .rejected_token
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(token.to_owned());
    }

    /// Maps 401/403 to an error. A 403 can also mean that only this resource is
    /// off limits, so the token is checked with one read-only request before the
    /// session is given up. The original request is never repeated.
    async fn authorization_error(&self, token: &str, status: StatusCode) -> CommandError {
        if status == StatusCode::FORBIDDEN {
            let probe = self
                .http
                .get(format!("{}/v4/user/settings", self.base_url))
                .header(header::ACCEPT, "application/json")
                .bearer_auth(token)
                .header(header::COOKIE, format!("kkstrauth={token}"))
                .send()
                .await;
            let refused = probe.is_ok_and(|response| is_authorization_failure(response.status()));
            if !refused {
                return CommandError::forbidden();
            }
        }
        self.reject_token(token);
        CommandError::session_expired()
    }

    pub async fn login(
        &self,
        email: &str,
        password: &str,
    ) -> Result<KickbaseLoginResponse, CommandError> {
        let payload = KickbaseLoginRequest {
            em: email,
            pass: password,
            loy: false,
            rep: serde_json::json!({}),
        };

        let response = self
            .http
            .post(format!("{}/v4/user/login", self.base_url))
            .header(header::ACCEPT, "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|error| CommandError::network(readable_network_error(&error)))?;

        let status = response.status();
        let body = response.text().await.map_err(|_| {
            CommandError::invalid_response("Kickbase hat eine unlesbare Antwort geliefert.")
        })?;

        if !status.is_success() {
            return Err(CommandError::http(
                status.as_u16(),
                http_error_message(status, &body),
            ));
        }

        serde_json::from_str::<KickbaseLoginResponse>(&body).map_err(|_| {
            CommandError::invalid_response(
                "Der Login war erfolgreich, aber die Kickbase-Antwort hatte ein unbekanntes Format.",
            )
        })
    }

    pub async fn get_json(&self, token: &str, path: &str) -> Result<Value, CommandError> {
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .header(header::ACCEPT, "application/json")
            .bearer_auth(token)
            .header(header::COOKIE, format!("kkstrauth={token}"))
            .send()
            .await
            .map_err(|error| CommandError::network(readable_network_error(&error)))?;

        let status = response.status();
        let body = response.text().await.map_err(|_| {
            CommandError::invalid_response("Kickbase hat eine unlesbare Antwort geliefert.")
        })?;

        if !status.is_success() {
            if is_authorization_failure(status) {
                return Err(self.authorization_error(token, status).await);
            }

            return Err(CommandError::http(
                status.as_u16(),
                http_error_message(status, &body),
            ));
        }

        serde_json::from_str::<Value>(&body).map_err(|_| {
            CommandError::invalid_response(
                "Kickbase hat JSON in einem unbekannten Format geliefert.",
            )
        })
    }
    pub async fn get_bytes(&self, token: &str, path: &str) -> Result<Vec<u8>, CommandError> {
        let normalized = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };

        let response = self
            .http
            .get(format!("{}{normalized}", self.base_url))
            .bearer_auth(token)
            .header(header::COOKIE, format!("kkstrauth={token}"))
            .send()
            .await
            .map_err(|error| CommandError::network(readable_network_error(&error)))?;

        let status = response.status();
        if !status.is_success() {
            if is_authorization_failure(status) {
                return Err(self.authorization_error(token, status).await);
            }

            return Err(CommandError::http(
                status.as_u16(),
                "Ein Kickbase-Asset konnte nicht geladen werden.",
            ));
        }

        response
            .bytes()
            .await
            .map(|bytes| bytes.to_vec())
            .map_err(|_| {
                CommandError::invalid_response("Ein Kickbase-Asset konnte nicht gelesen werden.")
            })
    }

    pub async fn post_json(
        &self,
        token: &str,
        path: &str,
        payload: Option<Value>,
    ) -> Result<Value, CommandError> {
        let mut request = self
            .http
            .post(format!("{}{path}", self.base_url))
            .header(header::ACCEPT, "application/json")
            .bearer_auth(token)
            .header(header::COOKIE, format!("kkstrauth={token}"));
        if let Some(payload) = payload {
            request = request.json(&payload);
        }
        self.read_json_response(
            token,
            request
                .send()
                .await
                .map_err(|error| CommandError::network(readable_network_error(&error)))?,
        )
        .await
    }

    pub async fn delete_json(&self, token: &str, path: &str) -> Result<Value, CommandError> {
        let response = self
            .http
            .delete(format!("{}{path}", self.base_url))
            .header(header::ACCEPT, "application/json")
            .bearer_auth(token)
            .header(header::COOKIE, format!("kkstrauth={token}"))
            .send()
            .await
            .map_err(|error| CommandError::network(readable_network_error(&error)))?;
        self.read_json_response(token, response).await
    }

    async fn read_json_response(
        &self,
        token: &str,
        response: reqwest::Response,
    ) -> Result<Value, CommandError> {
        let status = response.status();
        let body = response.text().await.map_err(|_| {
            CommandError::invalid_response("Kickbase hat eine unlesbare Antwort geliefert.")
        })?;
        if !status.is_success() {
            if is_authorization_failure(status) {
                return Err(self.authorization_error(token, status).await);
            }
            return Err(CommandError::http(
                status.as_u16(),
                http_error_message(status, &body),
            ));
        }
        if body.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str::<Value>(&body).or(Ok(Value::String(body)))
    }
}

fn is_authorization_failure(status: StatusCode) -> bool {
    matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)
}

fn http_error_message(status: StatusCode, body: &str) -> String {
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return "Die Kickbase-Session ist nicht mehr gültig.".to_string();
    }

    if status == StatusCode::TOO_MANY_REQUESTS {
        return "Zu viele Anfragen an Kickbase. Bitte versuche es gleich erneut.".to_string();
    }

    if status.is_server_error() {
        return "Kickbase ist gerade nicht verfügbar.".to_string();
    }

    if let Ok(json) = serde_json::from_str::<Value>(body) {
        for key in ["message", "msg", "error"] {
            if let Some(message) = json.get(key).and_then(Value::as_str) {
                if !message.trim().is_empty() {
                    return message.to_string();
                }
            }
        }
    }

    format!(
        "Kickbase hat die Anfrage abgelehnt (HTTP {}).",
        status.as_u16()
    )
}

fn readable_network_error(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "Die Verbindung zu Kickbase hat zu lange gedauert.".to_string()
    } else if error.is_connect() {
        "Kickbase konnte nicht erreicht werden. Prüfe deine Internetverbindung.".to_string()
    } else {
        "Beim Verbinden mit Kickbase ist ein Netzwerkfehler aufgetreten.".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread::JoinHandle,
    };

    /// Answers one request per given status and returns the request lines.
    fn serve(statuses: Vec<u16>) -> (KickbaseClient, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("local listener");
        let address = listener.local_addr().expect("local address");
        let server = std::thread::spawn(move || {
            statuses
                .into_iter()
                .map(|status| {
                    let (mut stream, _) = listener.accept().expect("request");
                    let mut buffer = [0u8; 4096];
                    let read = stream.read(&mut buffer).expect("request bytes");
                    write!(
                        stream,
                        "HTTP/1.1 {status} Test\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
                    )
                    .expect("response");
                    String::from_utf8_lossy(&buffer[..read])
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .to_owned()
                })
                .collect()
        });
        let mut client = KickbaseClient::new().expect("client");
        client.base_url = format!("http://{address}").into();
        (client, server)
    }

    #[test]
    fn unauthorized_response_rejects_only_the_used_token() {
        let (client, server) = serve(vec![401]);
        let error = tauri::async_runtime::block_on(client.get_json("old", "/v4/test"))
            .expect_err("unauthorized");
        assert_eq!(error.code, "SESSION_EXPIRED");
        assert!(client.is_rejected("old"));
        assert!(!client.is_rejected("new"));
        assert_eq!(server.join().expect("server").len(), 1);
    }

    #[test]
    fn forbidden_resource_keeps_a_working_session() {
        let (client, _server) = serve(vec![403, 200]);
        let error = tauri::async_runtime::block_on(client.get_json("token", "/v4/test"))
            .expect_err("forbidden");
        assert_eq!(
            (error.code, error.status),
            ("KICKBASE_HTTP_ERROR", Some(403))
        );
        assert!(!client.is_rejected("token"));
    }

    #[test]
    fn refused_write_is_sent_only_once() {
        let (client, server) = serve(vec![403, 401]);
        let error = tauri::async_runtime::block_on(client.post_json("token", "/v4/write", None))
            .expect_err("refused write");
        assert_eq!(error.code, "SESSION_EXPIRED");
        assert!(client.is_rejected("token"));
        let requests = server.join().expect("server");
        assert!(requests[0].starts_with("POST /v4/write"));
        assert!(requests[1].starts_with("GET /v4/user/settings"));
    }
}
