use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use toolkit::llm::{chat_url, ChatClient, LlmConfig, LlmError, UreqChatClient};

/// One-shot HTTP stub: reads one request, replies once, then stops.
struct Stub {
    endpoint: String,
    requests: Arc<Mutex<Vec<String>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Stub {
    fn reply(status: u16, body: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a stub port");
        let port = listener.local_addr().expect("stub address").port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        let body = body.to_string();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept the request");
            let request = read_request(&mut stream);
            seen.lock().expect("stub requests").push(request);
            let reply = format!(
                "HTTP/1.1 {status} Stub\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).expect("write the reply");
        });
        Self {
            endpoint: format!("http://127.0.0.1:{port}/v1"),
            requests,
            handle: Some(handle),
        }
    }

    fn request(&self) -> String {
        self.requests.lock().expect("stub requests")[0].clone()
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn read_request(stream: &mut TcpStream) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("stub timeout");
    let mut reader = BufReader::new(&mut *stream);
    let mut head = String::new();
    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).expect("read a header line");
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            content_length = value.trim().parse().expect("content length");
        }
        head.push_str(&line);
    }
    let mut body = vec![0u8; content_length];
    reader.read_exact(&mut body).expect("read the body");
    format!("{head}\r\n{}", String::from_utf8(body).expect("utf-8 body"))
}

fn config(endpoint: &str) -> LlmConfig {
    LlmConfig {
        endpoint: endpoint.to_string(),
        model: "fake-model".to_string(),
    }
}

#[test]
fn asks_chat_completions_with_the_bearer_key_and_returns_the_message() {
    let server = Stub::reply(
        200,
        r#"{"choices":[{"message":{"content":"Hello! How can I help?"}}]}"#,
    );
    let client = UreqChatClient::new(Duration::from_secs(5));

    let answer = client
        .chat(&config(&server.endpoint), "sk-test", "Hello")
        .expect("the stub answers");

    assert_eq!(answer, "Hello! How can I help?");
    let request = server.request();
    assert!(
        request.starts_with("POST /v1/chat/completions"),
        "request line: {request}"
    );
    assert!(
        request
            .to_ascii_lowercase()
            .contains("authorization: bearer sk-test"),
        "request headers: {request}"
    );
    let body = request.split("\r\n\r\n").nth(1).expect("request body");
    assert!(body.contains("\"model\":\"fake-model\""), "body: {body}");
    assert!(body.contains("Hello"), "body: {body}");
}

#[test]
fn a_401_is_a_rejected_key() {
    let server = Stub::reply(401, r#"{"error":{"message":"Incorrect API key"}}"#);
    let client = UreqChatClient::new(Duration::from_secs(5));

    let error = client
        .chat(&config(&server.endpoint), "sk-wrong", "Hello")
        .expect_err("the key is rejected");

    assert_eq!(error, LlmError::RejectedKey);
}

#[test]
fn a_403_is_a_rejected_key() {
    let server = Stub::reply(403, r#"{"error":{"message":"Forbidden"}}"#);
    let client = UreqChatClient::new(Duration::from_secs(5));

    let error = client
        .chat(&config(&server.endpoint), "sk-wrong", "Hello")
        .expect_err("the key is rejected");

    assert_eq!(error, LlmError::RejectedKey);
}

#[test]
fn a_refused_connection_is_an_unreachable_endpoint() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    let endpoint = format!(
        "http://127.0.0.1:{}/v1",
        listener.local_addr().expect("address").port()
    );
    drop(listener);
    let client = UreqChatClient::new(Duration::from_secs(2));

    let error = client
        .chat(&config(&endpoint), "sk-test", "Hello")
        .expect_err("nothing listens there");

    assert_eq!(error, LlmError::Unreachable);
}

#[test]
fn an_other_status_or_unreadable_reply_is_a_failure() {
    let server = Stub::reply(500, r#"{"error":{"message":"boom"}}"#);
    let client = UreqChatClient::new(Duration::from_secs(5));
    let error = client
        .chat(&config(&server.endpoint), "sk-test", "Hello")
        .expect_err("the server failed");
    assert!(matches!(error, LlmError::Failed(_)), "error: {error:?}");

    let server = Stub::reply(200, "not json");
    let error = client
        .chat(&config(&server.endpoint), "sk-test", "Hello")
        .expect_err("the reply is unreadable");
    assert!(matches!(error, LlmError::Failed(_)), "error: {error:?}");
}

#[test]
fn the_chat_url_is_the_endpoint_plus_chat_completions() {
    assert_eq!(
        chat_url(" https://api.example.com/v1/ "),
        "https://api.example.com/v1/chat/completions"
    );
    assert_eq!(
        chat_url("http://127.0.0.1:8080/"),
        "http://127.0.0.1:8080/chat/completions"
    );
}
